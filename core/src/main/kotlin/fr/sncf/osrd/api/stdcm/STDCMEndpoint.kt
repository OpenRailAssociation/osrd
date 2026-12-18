@file:OptIn(ExperimentalSerializationApi::class)

package fr.sncf.osrd.api.stdcm

import com.google.common.collect.Range
import com.google.common.collect.TreeRangeSet
import com.rabbitmq.client.AMQP
import com.rabbitmq.client.Channel
import com.squareup.moshi.Json
import com.squareup.moshi.JsonAdapter
import com.squareup.moshi.Moshi
import com.squareup.moshi.kotlin.reflect.KotlinJsonAdapterFactory
import fr.sncf.osrd.api.*
import fr.sncf.osrd.api.pathfinding.PathfindingBlockResponse
import fr.sncf.osrd.api.pathfinding.runPathfindingBlockPostProcessing
import fr.sncf.osrd.api.standalone_sim.*
import fr.sncf.osrd.cli.*
import fr.sncf.osrd.conflicts.ParsedRequirements
import fr.sncf.osrd.conflicts.RequirementType
import fr.sncf.osrd.envelope.concatenateAndShiftEnvelopes
import fr.sncf.osrd.envelope_sim.Comfort
import fr.sncf.osrd.envelope_sim.PhysicsRollingStock
import fr.sncf.osrd.envelope_sim.allowances.AllowanceValue
import fr.sncf.osrd.envelope_sim.allowances.AllowanceValue.Percentage
import fr.sncf.osrd.envelope_sim.allowances.AllowanceValue.TimePerDistance
import fr.sncf.osrd.envelope_sim_infra.computeMRSP
import fr.sncf.osrd.path.interfaces.hasDuplicateTracks
import fr.sncf.osrd.pathfinding.Pathfinding
import fr.sncf.osrd.railjson.schema.common.graph.EdgeDirection
import fr.sncf.osrd.railjson.schema.schedule.RJSTrainStop
import fr.sncf.osrd.reporting.exceptions.ErrorType
import fr.sncf.osrd.reporting.exceptions.OSRDError
import fr.sncf.osrd.signaling.etcs_level2.ETCS_LEVEL2
import fr.sncf.osrd.sim_infra.api.*
import fr.sncf.osrd.sim_infra.impl.TemporarySpeedLimitManager
import fr.sncf.osrd.sim_infra.impl.getChunkLocationFromTrackLocation
import fr.sncf.osrd.sim_infra.impl.getChunkLocationOperationalPoints
import fr.sncf.osrd.standalone_sim.makeElectricalProfiles
import fr.sncf.osrd.standalone_sim.makeMRSPResponse
import fr.sncf.osrd.standalone_sim.result.ElectrificationRange
import fr.sncf.osrd.standalone_sim.runScheduleMetadataExtractor
import fr.sncf.osrd.stdcm.STDCMCompleteResult
import fr.sncf.osrd.stdcm.STDCMPartialResult
import fr.sncf.osrd.stdcm.graph.STDCMGraph
import fr.sncf.osrd.stdcm.graph.checkPlannedStepsAndMaybeIndex
import fr.sncf.osrd.stdcm.graph.findPath
import fr.sncf.osrd.stdcm.graph.logger
import fr.sncf.osrd.stdcm.infra_exploration.ExplorerStep
import fr.sncf.osrd.stdcm.infra_exploration.FORCED_OP_STOP_DURATION
import fr.sncf.osrd.stdcm.infra_exploration.PlannedTimingData
import fr.sncf.osrd.stdcm.preprocessing.implementation.makeBlockAvailability
import fr.sncf.osrd.stdcm.tracing.FailureCombiner
import fr.sncf.osrd.stdcm.tracing.FailureExplainer
import fr.sncf.osrd.stdcm.tracing.ProgressCallback
import fr.sncf.osrd.stdcm.tracing.STDCMMetadataRecorder
import fr.sncf.osrd.stdcm.tracing.STDCMProgress
import fr.sncf.osrd.stdcm.tracing.STDCMProgressStatus
import fr.sncf.osrd.stdcm.tracing.recordSTDCMInputMetadata
import fr.sncf.osrd.stdcm.tracing.recordSTDCMMetadata
import fr.sncf.osrd.train.RollingStock
import fr.sncf.osrd.train.TrainStop
import fr.sncf.osrd.utils.Direction
import fr.sncf.osrd.utils.DistanceRangeMap
import fr.sncf.osrd.utils.DistanceRangeMap.RangeMapEntry
import fr.sncf.osrd.utils.distanceRangeMapOf
import fr.sncf.osrd.utils.offsetRangeMapOf
import fr.sncf.osrd.utils.units.*
import io.opentelemetry.api.trace.Span
import io.opentelemetry.api.trace.SpanKind
import io.opentelemetry.instrumentation.annotations.WithSpan
import java.io.File
import java.time.Duration
import java.time.Duration.between
import java.time.Duration.ofMillis
import java.time.LocalDateTime
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.TreeMap
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.ExperimentalSerializationApi

class STDCMEndpoint(
    private val infraManager: InfraProvider,
    private val timetableCacheManager: TimetableCacheManager,
    private val s3Context: S3Context? = null,
) : Take {
    data class STDCMFinalResult(
        @Json(name = "status") val status: STDCMProgressStatus,
        @Json(name = "result") val result: STDCMResponse,
    ) {
        companion object {
            val adapter: JsonAdapter<STDCMFinalResult> =
                Moshi.Builder()
                    .addLast(STDCMResponse::class.java, stdcmResponseAdapter)
                    .addLast(KotlinJsonAdapterFactory())
                    .build()
                    .adapter(STDCMFinalResult::class.java)
        }
    }

    override fun requiresQueueCtx(): Boolean {
        // We need access to the queue to send the intermediate STDCM progress payloads
        return true
    }

    @Throws(OSRDError::class)
    override fun act(req: Request, ctx: Take.QueueContext?): Response {
        // Parse request input
        val request = readRequest(req) ?: return RsWithStatus(RsText("missing request body"), 400)

        val logRequest = System.getenv("LOG_STDCM_REQUESTS")
        if (logRequest?.equals("true", ignoreCase = true) == true) {
            val time = LocalDateTime.now()
            val formatted = time.format(DateTimeFormatter.ofPattern("MM-dd-HH:mm:ss:SSS"))
            val filename = "stdcm-$formatted.json"
            Span.current()?.setAttribute("request-file", filename)
            File(filename).printWriter().use {
                it.println(stdcmRequestAdapter.indent("    ").toJson(request))
            }
        }

        s3Context?.writeSTDCMFile("input_payload.json") { stdcmRequestAdapter.toJson(request) }

        return STDCMMetadataRecorder.withNewRecorder(s3Context) {
            recordSTDCMInputMetadata(request)
            run(request, ctx)
        }
    }

    @WithSpan(value = "Reading request content", kind = SpanKind.SERVER)
    private fun readRequest(req: Request): STDCMRequest? {
        val body = req.body()
        return stdcmRequestAdapter.fromJson(body)
    }

    /** Process the given parsed request */
    @WithSpan(value = "Processing STDCM request", kind = SpanKind.SERVER)
    fun run(request: STDCMRequest, ctx: Take.QueueContext?): Response {
        logger.info(
            "Request received: start=${request.startTime}, max duration=${request.maximumRunTime}",
        )
        return try {
            // parse input data
            val infra = infraManager.getInfra(request.infra, request.expectedVersion)
            val allowedTrackSections = parseTrackSectionIds(infra, request.allowedTrackSections)
            val temporarySpeedLimitManager =
                buildTemporarySpeedLimitManager(infra, request.temporarySpeedLimits)

            val consistConfigurations =
                request.consistSchedule.values.map { it ->
                    it.copy(
                        supportedSignalingSystems =
                            it.supportedSignalingSystems.filter {
                                // Ignoring ETCS as it is not (yet) supported for STDCM
                                it != ETCS_LEVEL2.id
                            },
                    )
                }
            val requestConsistSchedule =
                request.consistSchedule.copy(values = consistConfigurations)
            val consistSchedules =
                ConsistSchedule(
                    requestConsistSchedule,
                    infra,
                    allowedTrackSections,
                    request.pathItems.size,
                )

            val maxRollingStockLength = consistSchedules.rollingStocks.maxOf { it.length }.meters
            val steps =
                parseSteps(
                    infra,
                    request.pathItems,
                    request.startTime,
                    maxRollingStockLength,
                )
            val forcedOpStops =
                parseForcedOpStops(
                    infra,
                    request.forcedOpStops,
                    steps.first(),
                    maxRollingStockLength,
                )

            val requirements = getRequirements(request, infra, timetableCacheManager)

            val fullFailureExplainer =
                FailureExplainer(request.startTime, infra.rawInfra, infra.blockInfra)

            val workSchedulesFailureExplainer =
                FailureExplainer(
                    request.startTime,
                    infra.rawInfra,
                    infra.blockInfra,
                    conflictTypesToRegister = setOf(RequirementType.WORK_SCHEDULE),
                )

            val failureCombiner =
                FailureCombiner(listOf(fullFailureExplainer, workSchedulesFailureExplainer))

            var callback: ProgressCallback? = null
            if (ctx != null) {
                callback = { progressCallback(ctx.chan, ctx.replyTo, ctx.correlationId, it) }
            }

            // Run the STDCM pathfinding
            val path =
                findPath(
                    infra,
                    consistSchedules,
                    request.comfort,
                    0.0,
                    steps,
                    forcedOpStops,
                    makeBlockAvailability(
                        requirements.requirements,
                        gridMarginBeforeTrain = request.timeGapBefore.seconds,
                        gridMarginAfterTrain = request.timeGapAfter.seconds,
                        timeStep = request.timeStep!!.seconds,
                        requirementsWithMetadata = requirements,
                    ),
                    request.timeStep.seconds,
                    request.maximumDepartureDelay!!.seconds,
                    request.maximumRunTime.seconds,
                    request.consistSchedule.values[0].speedLimitTag,
                    parseMarginValue(request.margin),
                    Pathfinding.TIMEOUT,
                    temporarySpeedLimitManager,
                    STDCMGraph.SearchMetadata(request.startTime, requirements.metadata, s3Context),
                    failureCombiner,
                    callback,
                )

            fullFailureExplainer.saveReport(s3Context)
            // STDCM has found a valid solution: path is complete and has no duplicate tracks.
            // Return the result with the complete path and simulation.
            if (path is STDCMCompleteResult && !path.trainPath.hasDuplicateTracks()) {
                val pathfindingResponse =
                    runPathfindingBlockPostProcessing(
                        infra,
                        path.trainPath,
                        path.pathItemOffsets,
                        path.backtrackIndexes,
                    )

                val simulationResponse =
                    buildSimResponse(
                        infra,
                        path,
                        request.consistSchedule.values[0].speedLimitTag,
                        temporarySpeedLimitManager,
                        request.comfort,
                    )

                val departureTime =
                    request.startTime.plus(ofMillis((path.departureTime * 1000).toLong()))

                logDebugData(
                    infra.rawInfra,
                    path,
                    simulationResponse,
                    departureTime,
                    requirements.metadata,
                    s3Context,
                )

                recordSTDCMMetadata("result", "success")
                val result = STDCMSuccess(simulationResponse, pathfindingResponse, departureTime)
                val response = STDCMFinalResult(status = STDCMProgressStatus.DONE, result = result)
                return RsJson(RsWithBody(STDCMFinalResult.adapter.toJson(response)))
            }

            val report = workSchedulesFailureExplainer.makeReport()
            val mostBlockingWorkSchedules =
                report.largestConflicts.map { ConflictingWorkSchedule(it.source.id, it.lastOPId) }
            val nearestToDestinationWorkSchedules =
                report.closestConflicts.map { ConflictingWorkSchedule(it.source.id, it.lastOPId) }
            var partialPathfindingResult: PathfindingBlockResponse? = null
            var lastReachedOperationalPoint: LastReachedOperationalPoint? = null

            // No solution was found, but STDCM managed to go up to a certain point: return the
            // corresponding partial path if it has no duplicated tracks.
            if (path is STDCMPartialResult && !path.trainPath.hasDuplicateTracks()) {
                partialPathfindingResult =
                    runPathfindingBlockPostProcessing(
                        infra,
                        path.trainPath,
                        path.pathItemOffsets,
                        path.backtrackIndexes,
                    )
                val id =
                    path.trainPath
                        .getOperationalPointParts()
                        .asSequence()
                        .map {
                            infra.rawInfra.getOperationalPointPartOpId(it.value)
                        }
                        .lastOrNull()
                if (id != null) {
                    val arrivalTime =
                        request.startTime.plus(
                            Duration.ofSeconds(path.earliestReachableTime.toLong()),
                        )
                    lastReachedOperationalPoint =
                        LastReachedOperationalPoint(id, path.geoPoint, arrivalTime)
                }
            }
            // STDCM found a valid solution, but it found unavoidable conflicts in the
            // post-processing. Return the corresponding blocking work schedules.
            // TODO : check with PO for this behaviour
            recordSTDCMMetadata("result", "path_not_found")
            recordSTDCMMetadata("has_partial_path", path is STDCMPartialResult)
            val result =
                PathNotFound(
                    mostBlockingWorkSchedules.distinct(),
                    nearestToDestinationWorkSchedules,
                    partialPathfindingResult,
                    lastReachedOperationalPoint,
                )
            val response = STDCMFinalResult(status = STDCMProgressStatus.DONE, result = result)
            RsJson(RsWithBody(STDCMFinalResult.adapter.toJson(response)))
        } catch (ex: Throwable) {
            recordSTDCMMetadata("result", "error")
            recordSTDCMMetadata("error", ex.javaClass.simpleName)
            ExceptionHandler.handle(ex)
        }
    }

    companion object {
        /**
         * If the env variable is set, dump a json file there with all data that may be relevant for
         * debug. The feature and env variable isn't properly documented yet, it should soon be
         * linked to an object storage.
         */
        fun logDebugData(
            infra: RawInfra,
            path: STDCMCompleteResult,
            simulationResponse: SimulationSuccess,
            departureTime: ZonedDateTime,
            requirements: Map<ZoneId, List<STDCMTimetableData.DetailedRequirement>>,
            s3Context: S3Context? = null,
        ) {
            val stringDebugData by lazy {
                OutputSimDebugData.adapter.toJson(
                    generateDebugData(infra, path, simulationResponse, departureTime, requirements),
                )
            }

            val filename = System.getenv("STDCM_DEBUG_DATA_FILENAME")
            if (filename != null) {
                File(filename).writeText(stringDebugData)
            }

            s3Context?.writeSTDCMFile("output_simulation_data.json") { stringDebugData }
        }

        /** Build the simulation part of the response */
        fun buildSimResponse(
            infra: FullInfra,
            path: STDCMCompleteResult,
            speedLimitTag: String?,
            temporarySpeedLimitManager: TemporarySpeedLimitManager?,
            comfort: Comfort,
        ): SimulationSuccess {
            val scheduleItems = parseSimulationScheduleItems(path.stopResults).toMutableList()
            // Add a short stop at the end to avoid signal propagation
            scheduleItems.add(
                SimulationScheduleItem(
                    path.trainPath.getLength(),
                    null,
                    StopDetails(0.1.seconds, RJSTrainStop.RJSReceptionSignal.STOP, false),
                ),
            )
            val reportTrain =
                runScheduleMetadataExtractor(
                    path.envelope,
                    path.trainPath,
                    infra,
                    path.rollingStocks as DistanceRangeMap<PhysicsRollingStock>,
                    scheduleItems,
                )

            // Lighter description of the same simulation result
            val simpleReportTrain =
                ReportTrain(
                    reportTrain.positions,
                    reportTrain.times,
                    reportTrain.speeds,
                    reportTrain.energyConsumption,
                    reportTrain.pathItemTimes,
                    reportTrain.driverActions,
                )
            val speedLimits =
                concatenateAndShiftEnvelopes(
                    path.rollingStocks.map {
                        computeMRSP(
                            path.trainPath.subPath(Offset(it.lower), Offset(it.upper)),
                            it.value,
                            false,
                            speedLimitTag,
                            temporarySpeedLimitManager,
                        )
                    },
                )

            // All simulations are the same for now
            return SimulationSuccess(
                base = simpleReportTrain,
                provisional = simpleReportTrain,
                finalOutput = reportTrain,
                mrsp = makeMRSPResponse(speedLimits),
                electricalProfiles =
                    buildSTDCMElectricalProfiles(path, path.rollingStocks, comfort),
            )
        }

        /** Build the electrical profiles from the path */
        fun buildSTDCMElectricalProfiles(
            path: STDCMCompleteResult,
            rollingStocks: DistanceRangeMap<RollingStock>,
            comfort: Comfort,
        ): RangeValues<ElectricalProfileValue> {
            var currentOffset = 0.0.meters
            val electricalProfiles = rollingStocks.map {
                val electrificationMap =
                    path.trainPath
                        .subPath(Offset(it.lower), Offset(it.upper))
                        .getElectrificationMap(
                            it.value.basePowerClass,
                            offsetRangeMapOf(),
                            it.value.powerRestrictions,
                            false,
                        )
                val curvesAndConditions =
                    it.value.mapTractiveEffortCurves(electrificationMap, comfort)
                val electrificationRanges =
                    ElectrificationRange.from(
                        curvesAndConditions.conditions,
                        electrificationMap,
                    )
                val electricalProfiles =
                    makeElectricalProfiles(electrificationRanges).shifted(currentOffset)
                currentOffset = it.upper
                electricalProfiles
            }
            return electricalProfiles.reduce { acc, newRange ->
                RangeValues(
                    internalBoundaries = acc.internalBoundaries + newRange.internalBoundaries,
                    values = acc.values + newRange.values,
                )
            }
        }
    }
}

@WithSpan(value = "Parsing speed limits", kind = SpanKind.SERVER)
fun buildTemporarySpeedLimitManager(
    infra: FullInfra,
    speedLimits: Collection<STDCMTemporarySpeedLimit>,
): TemporarySpeedLimitManager {
    val outputSpeedLimits: MutableMap<DirTrackChunkId, DistanceRangeMap<SpeedLimitProperty>> =
        mutableMapOf()
    for (speedLimit in speedLimits) {
        for (trackRange in speedLimit.trackRanges) {
            val trackSection =
                infra.rawInfra.getTrackSectionFromName(trackRange.trackSection) ?: continue
            val trackChunks = infra.rawInfra.getTrackSectionChunks(trackSection)
            for (trackChunkId in trackChunks) {
                val trackChunkLength = infra.rawInfra.getTrackChunkLength(trackChunkId).distance
                val chunkStartOffset = infra.rawInfra.getTrackChunkOffset(trackChunkId)
                val chunkEndOffset = chunkStartOffset + trackChunkLength
                if (chunkEndOffset < trackRange.begin || trackRange.end < chunkStartOffset) {
                    continue
                }
                val startOffset = Distance.max(0.meters, trackRange.begin - chunkStartOffset)
                val endOffset = Distance.min(trackChunkLength, trackRange.end - chunkStartOffset)
                val direction =
                    when (trackRange.direction) {
                        EdgeDirection.START_TO_STOP -> Direction.INCREASING
                        EdgeDirection.STOP_TO_START -> Direction.DECREASING
                    }
                val dirTrackChunkId = DirTrackChunkId(trackChunkId, direction)
                val chunkSpeedLimitRangeMap =
                    distanceRangeMapOf(
                        RangeMapEntry(
                            startOffset,
                            endOffset,
                            SpeedLimitProperty(
                                Speed.fromMetersPerSecond(speedLimit.speedLimit),
                                null,
                            ),
                        ),
                    )
                if (outputSpeedLimits.contains(dirTrackChunkId)) {
                    outputSpeedLimits[dirTrackChunkId]!!.updateMap(
                        chunkSpeedLimitRangeMap,
                        { s1, s2 ->
                            if (s1.speed < s2.speed) {
                                s1
                            } else {
                                s2
                            }
                        },
                    )
                } else {
                    outputSpeedLimits[dirTrackChunkId] = chunkSpeedLimitRangeMap
                }
            }
        }
    }
    return TemporarySpeedLimitManager(outputSpeedLimits)
}

fun pathItemsInitialCleanup(pathItems: List<STDCMPathItem>): List<STDCMPathItem> {
    return pathItems.mapIndexed { index, it ->
        // Any direction is possible at the start or end, so backtracking makes no sense.
        // Remove it right away to avoid later guards
        val canBacktrack =
            if (index == 0 || index == pathItems.size - 1) false else it.pathItem.canBacktrack

        // Semantically a stop at the start location doesn't change anything,
        // it's not *wrong* so there's no error, but it's easier to consider
        // that it's not a stop.
        // TODO: it may imply some requirement later (when train doesn't "appear from a portal")
        val stopDuration = if (index == 0) null else it.stopDuration

        it.copy(
            pathItem = it.pathItem.copy(canBacktrack = canBacktrack),
            stopDuration = stopDuration,
        )
    }
}

/**
 * Returns the block locations corresponding to the input stdcm path items.
 *
 * Except for the start and end of the path, the block locations are moved further along the block.
 * In most cases, they will really be moved until the end of the block, but it's capped by the
 * rolling stock's length to avoid going too far on "weird" data. [offsetToAdd] is said length, and
 * corresponds to the maximum possible rolling stock length, considering consist changes.
 *
 * This shift makes it so the train doesn't stop in between blocks if possible, and doesn't generate
 * occupations for 2 blocks during said stop.
 */
fun parseSteps(
    infra: FullInfra,
    pathItems: List<STDCMPathItem>,
    startTime: ZonedDateTime,
    offsetToAdd: Distance,
): List<ExplorerStep> {
    if (pathItems.last().stopDuration == null) {
        throw OSRDError(ErrorType.MissingLastSTDCMStop)
    }
    if (pathItems.any { it.stopDuration == null && it.stepTimingData != null }) {
        throw OSRDError(ErrorType.InvalidSTDCMStepWithTimingData)
    }

    val (valid, _) = checkPlannedStepsAndMaybeIndex(pathItems.map { it.stepTimingData })
    if (!valid) {
        throw OSRDError(ErrorType.InvalidSTDCMStepWithTimingData)
    }

    val cleanedPathItems = pathItemsInitialCleanup(pathItems)

    val trackLocations = cleanedPathItems.map { stdcmPathItem ->
        stdcmPathItem.pathItem.locations.map { parseRJSTrackLocation(infra.rawInfra, it) }
    }
    val chunkLocations = trackLocations.map { trackList ->
        trackList.map { infra.rawInfra.getChunkLocationFromTrackLocation(it) }
    }
    return cleanedPathItems
        .mapIndexed { index, it ->
            ExplorerStep(
                locations =
                    if (index != 0 && index != cleanedPathItems.size - 1) {
                        val destinationBlocks =
                            infra.blockInfra.findChunkLocationBlocks(
                                infra.rawInfra,
                                chunkLocations.last(),
                            )
                        infra.blockInfra
                            .findChunkLocationBlocks(infra.rawInfra, chunkLocations[index])
                            .map { waypointBlock ->
                                infra.blockInfra
                                    .findStopPositionAtEndOfBlockConsideringRollingStock(
                                        waypointBlock,
                                        destinationBlocks,
                                        offsetToAdd,
                                    )
                            }
                    } else {
                        infra.blockInfra.findChunkLocationBlocks(
                            infra.rawInfra,
                            chunkLocations[index],
                        )
                    },
                opIds =
                    chunkLocations
                        .flatten()
                        .flatMap { infra.rawInfra.getChunkLocationOperationalPoints(it) }
                        .toSet(),
                duration = it.stopDuration?.seconds,
                canBacktrack = it.pathItem.canBacktrack,
                plannedTimingData =
                    if (it.stepTimingData != null)
                        PlannedTimingData(
                            TimeDelta(between(startTime, it.stepTimingData.arrivalTime).toMillis()),
                            it.stepTimingData.arrivalTimeToleranceBefore,
                            it.stepTimingData.arrivalTimeToleranceAfter,
                        )
                    else null,
                stepTypes =
                    if (it.stopDuration != null) setOf(StepType.INPUT_STOP)
                    else setOf(StepType.INPUT_WAYPOINT),
                inputStepIndex = index,
            )
        }
        .toList()
}

/** This is what's kept in cache: the data used to identify conflicts, and some metadata. */
class RequirementsWithMetadata(
    // Map of (un)available times, in a format that enables fast queries during the search
    val requirements: ParsedRequirements,
    // Metadata for the occupied ranges, to identify which train it comes from.
    // Used in the generated trace data to see where the new train fits in an external timetable.
    val metadata: Map<ZoneId, List<STDCMTimetableData.DetailedRequirement>>,
)

/**
 * Collect all spacing requirements in an easily fetchable format. Combines both train requirements
 * and work schedules.
 */
fun getRequirements(
    request: STDCMRequest,
    infra: FullInfra,
    timetableCacheManager: TimetableCacheManager,
): RequirementsWithMetadata {
    val requirements = mutableMapOf<ZoneId, TreeRangeSet<Double>>()
    val metadata = mutableMapOf<ZoneId, MutableList<STDCMTimetableData.DetailedRequirement>>()

    // Train and work schedule requirements are both relative to EPOCH.
    // Shift them into the search window.
    val searchWindowBeginEpoch = request.startTime.durationSinceEpoch()
    val searchWindowEndEpoch =
        searchWindowBeginEpoch +
            request.maximumDepartureDelay!!.seconds +
            request.maximumRunTime.seconds

    for (convertedWorkSchedule in
        convertWorkScheduleCollection(infra.rawInfra, request.workSchedules)) {
        for (spacingReq in convertedWorkSchedule.spacingRequirements) {
            val begin = spacingReq.beginTime - searchWindowBeginEpoch
            val end = spacingReq.endTime - searchWindowBeginEpoch
            val set = requirements.computeIfAbsent(spacingReq.zone) { TreeRangeSet.create() }
            set.add(Range.closedOpen(begin, end))
            metadata
                .computeIfAbsent(spacingReq.zone) { mutableListOf() }
                .add(STDCMTimetableData.DetailedRequirement(begin, end, convertedWorkSchedule.id))
        }
    }

    val trainRequirements = runBlocking { timetableCacheManager.get(infra, request.timetableId) }
    for ((zoneId, rangeSet) in trainRequirements.zoneUses) {
        val setBuilder = requirements.computeIfAbsent(zoneId) { TreeRangeSet.create() }
        for (range in rangeSet.asRanges()) {
            // Filter out unnecessary requirements
            val included =
                range.upperEndpoint() > searchWindowBeginEpoch &&
                    range.lowerEndpoint() < searchWindowEndEpoch
            if (included) {
                val newRange =
                    Range.range(
                        range.lowerEndpoint() - searchWindowBeginEpoch,
                        range.lowerBoundType(),
                        range.upperEndpoint() - searchWindowBeginEpoch,
                        range.upperBoundType(),
                    )
                setBuilder.add(newRange)
            }
        }
    }

    for (entry in trainRequirements.detailedRequirements) {
        val metadataList = metadata.computeIfAbsent(entry.key) { mutableListOf() }
        for (metadata in entry.value) {
            val included =
                metadata.from > searchWindowBeginEpoch && metadata.to < searchWindowEndEpoch
            if (included) {
                metadataList.add(
                    STDCMTimetableData.DetailedRequirement(
                        metadata.from - searchWindowBeginEpoch,
                        metadata.to - searchWindowBeginEpoch,
                        metadata.source,
                    ),
                )
            }
        }
    }
    return RequirementsWithMetadata(
        requirements.mapValues { rangeSet ->
            TreeMap(rangeSet.value.asRanges().associateBy { it.upperEndpoint() })
        },
        metadata,
    )
}

fun parseMarginValue(margin: MarginValue): AllowanceValue? {
    return when (margin) {
        is MarginValue.MinPer100Km -> {
            TimePerDistance(margin.value)
        }

        is MarginValue.Percentage -> {
            Percentage(margin.percentage)
        }

        is MarginValue.None -> {
            null
        }
    }
}

private fun parseSimulationScheduleItems(
    trainStops: List<TrainStop>,
): List<SimulationScheduleItem> {
    return dedupScheduleItems(
        trainStops.map {
            val duration = if (it.duration > 0.0) it.duration.seconds else null
            val stopDetails =
                if (duration != null) StopDetails(duration, it.receptionSignal, false) else null
            SimulationScheduleItem(Offset(it.position.meters), null, stopDetails)
        },
    )
}

fun parseTrackSectionIds(infra: FullInfra, trackSectionNames: Set<String>): Set<TrackSectionId> {
    return trackSectionNames.mapNotNull { infra.rawInfra.getTrackSectionFromName(it) }.toSet()
}

/**
 * Returns the block locations of a given set of operational point stops.
 *
 * Except for the forced op stops located at the start of the path, the block locations are moved
 * further along the block. In most cases, they will really be moved until the end of the block, but
 * it's capped by the rolling stock's length to avoid going too far on "weird" data. [offsetToAdd]
 * is said length, and corresponds to the maximum possible rolling stock length, considering consist
 * changes.
 *
 * This shift makes it so the train doesn't stop in between blocks if possible, and doesn't generate
 * occupations for 2 blocks during said stop.
 */
fun parseForcedOpStops(
    infra: FullInfra,
    forcedOpStops: Set<OperationalPointStop>,
    originInputStep: ExplorerStep,
    offsetToAdd: Distance,
): Collection<ExplorerStep> {
    val res = mutableSetOf<ExplorerStep>()
    val originInputBlocks = originInputStep.locations.map { it.edge }

    for (forcedOpStop in forcedOpStops) {
        val opPartIds = infra.rawInfra.getOperationalPointParts(forcedOpStop.id)
        val locations = mutableListOf<BlockLocation>()
        if (opPartIds.isEmpty())
            logger.warn("Unknown Operational Point Stop ID {}", forcedOpStop.id)
        for (opPartId in opPartIds) {
            val chunkLocation =
                ChunkLocation(
                    infra.rawInfra.getOperationalPointPartChunk(opPartId),
                    infra.rawInfra.getOperationalPointPartChunkOffset(opPartId),
                )
            for (direction in Direction.entries) {
                locations.addAll(
                    infra.blockInfra
                        .findChunkLocationBlocks(infra.rawInfra, chunkLocation, direction)
                        .map {
                            // Do not move forced op stops at the origin of the path, else we'll
                            // stop at the beginning.
                            if (originInputBlocks.contains(it.edge)) {
                                it
                            } else {
                                infra.blockInfra
                                    .findStopPositionAtEndOfBlockConsideringRollingStock(
                                        it,
                                        setOf(),
                                        offsetToAdd,
                                    )
                            }
                        },
                )
            }
        }
        res.add(
            ExplorerStep(
                locations = locations,
                opIds = setOf(forcedOpStop.id),
                duration = FORCED_OP_STOP_DURATION.seconds,
                stepTypes =
                    when (forcedOpStop.stop_type) {
                        ForcedStopType.GENERAL_STOP -> setOf(StepType.INFRA_FORCED_STOP)
                        ForcedStopType.OVERTAKE -> setOf(StepType.INFRA_OVERTAKE_STOP)
                    },
            ),
        )
    }
    return res
}

private fun progressCallback(
    channel: Channel,
    replyTo: String,
    correlationId: String,
    data: STDCMProgress,
) {
    val properties =
        AMQP.BasicProperties()
            .builder()
            .headers(
                mapOf("x-non-terminating-response" to true, "x-status" to "ok".encodeToByteArray()),
            )
            .correlationId(correlationId)
            .build()
    val body = STDCMProgress.adapter.toJson(data).encodeToByteArray()

    channel.basicPublish("", replyTo, properties, body)
}
