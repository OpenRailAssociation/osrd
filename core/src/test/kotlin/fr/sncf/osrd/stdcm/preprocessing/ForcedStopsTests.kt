package fr.sncf.osrd.stdcm.preprocessing

import fr.sncf.osrd.api.ForcedStopType
import fr.sncf.osrd.api.OperationalPointStop
import fr.sncf.osrd.api.StepType
import fr.sncf.osrd.api.stdcm.parseForcedOpStops
import fr.sncf.osrd.railjson.schema.schedule.RJSTrainStop.RJSReceptionSignal.SHORT_SLIP_STOP
import fr.sncf.osrd.sim_infra.api.Block
import fr.sncf.osrd.sim_infra.api.BlockLocation
import fr.sncf.osrd.stdcm.STDCMCompleteResult
import fr.sncf.osrd.stdcm.STDCMPathfindingBuilder
import fr.sncf.osrd.stdcm.StopTests.Companion.checkStop
import fr.sncf.osrd.stdcm.infra_exploration.ExplorerStep
import fr.sncf.osrd.stdcm.infra_exploration.FORCED_OP_STOP_DURATION
import fr.sncf.osrd.train.TestTrains.VERY_SHORT_FAST_TRAIN
import fr.sncf.osrd.train.TrainStop
import fr.sncf.osrd.utils.DummyInfra
import fr.sncf.osrd.utils.Helpers
import fr.sncf.osrd.utils.units.Offset
import fr.sncf.osrd.utils.units.Offset.Companion.min
import fr.sncf.osrd.utils.units.meters
import fr.sncf.osrd.utils.units.seconds
import kotlin.test.Test
import kotlin.test.assertEquals
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.TestInstance
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.Arguments
import org.junit.jupiter.params.provider.MethodSource

private val SHORT_STOP_DURATION = 50.seconds
private val LONG_STOP_DURATION = 50000.seconds

@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class ForcedStopsTests {
    data class ForcedOpStopLocation(
        val blockId: Int,
        val blockOffset: Offset<Block>,
        val stepTypes: Set<StepType> = setOf(StepType.INFRA_FORCED_STOP),
    )

    data class StopScenario(
        val forcedStops: List<ForcedOpStopLocation>,
        val expectedPathStops: List<TrainStop>,
    )

    /**
     * Here we have 2 forced op stops, so 4 corresponding block locations to account for all
     * possible directions.
     *
     * 2 of these 4 locations are located on the start of the path: they should not be moved. The
     * other 2 should be moved further along by the rolling stock's length, or until they are
     * located at the end of their block.
     */
    @Test
    fun parseForcedOpStopsSmallInfraTests() {
        val infra = Helpers.fullInfraFromFile("small_infra/infra.json")
        val forcedOpStops =
            setOf(
                OperationalPointStop("South_West_station", ForcedStopType.GENERAL_STOP),
                OperationalPointStop("South_station", ForcedStopType.OVERTAKE),
            )
        val rsLengths = listOf(400.0, 1000.0)
        val actualParseForcedOpStops =
            parseForcedOpStops(
                    infra,
                    forcedOpStops,
                    ExplorerStep(
                        setOf(
                            BlockLocation(infra.blockInfra.blocks[96], Offset(2050.meters)),
                            BlockLocation(infra.blockInfra.blocks[97], Offset(500.meters)),
                        ),
                        inputStepIndex = 0,
                    ),
                    rsLengths.max().meters,
                )
                .toList()
        val expectedParseForcedOpStops =
            listOf(
                createForcedOpStopExplorerStep(
                    setOf(
                        BlockLocation(
                            infra.blockInfra.blocks[23],
                            min(
                                Offset((500.0 + rsLengths.max()).meters),
                                infra.blockInfra.getBlockLength(infra.blockInfra.blocks[23]),
                            ),
                        ),
                        BlockLocation(
                            infra.blockInfra.blocks[19],
                            min(
                                Offset((2730.0 + rsLengths.max()).meters),
                                infra.blockInfra.getBlockLength(infra.blockInfra.blocks[19]),
                            ),
                        ),
                    ),
                    setOf(StepType.INFRA_FORCED_STOP),
                    setOf("South_West_station"),
                ),
                // This block is located on the start of the path: its locations should not be
                // moved.
                createForcedOpStopExplorerStep(
                    setOf(
                        BlockLocation(
                            infra.blockInfra.blocks[96],
                            Offset(2050.meters),
                        ),
                        BlockLocation(
                            infra.blockInfra.blocks[97],
                            Offset(2200.meters),
                        ),
                    ),
                    setOf(StepType.INFRA_OVERTAKE_STOP),
                    setOf("South_station"),
                ),
            )
        assertThat(actualParseForcedOpStops)
            .usingRecursiveComparison()
            .ignoringCollectionOrder()
            .isEqualTo(expectedParseForcedOpStops)
    }

    @ParameterizedTest
    @MethodSource("forcedOpStopLocations")
    fun emptyTimetableWithForcedOpStopAndInputStop(stopScenario: StopScenario) {
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val blocks = listOf(firstBlock, secondBlock)
        val stdcmBuilder =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))

        stopScenario.forcedStops.forEach { stop ->
            stdcmBuilder.addForcedOpStop(
                createForcedOpStopExplorerStep(
                    setOf(BlockLocation(blocks[stop.blockId], stop.blockOffset)),
                    stop.stepTypes,
                ),
            )
        }
        val res =
            stdcmBuilder
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            stopScenario.expectedPathStops,
        )
    }

    private fun forcedOpStopLocations() =
        listOf(
            /*
            a --(forced stop)--> b --> c
            */
            Arguments.of(
                StopScenario(
                    forcedStops = listOf(ForcedOpStopLocation(0, Offset(40.0.meters))),
                    expectedPathStops =
                        listOf(
                            TrainStop(
                                40.0,
                                FORCED_OP_STOP_DURATION.seconds,
                                SHORT_SLIP_STOP,
                                setOf(StepType.INFRA_FORCED_STOP),
                            ),
                        ),
                ),
                /*
                a --> b --(forced stop)--> c
                */
                Arguments.of(
                    StopScenario(
                        forcedStops = listOf(ForcedOpStopLocation(1, Offset(40.0.meters))),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    140.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
                /*
                a --> b (forced stop)--> c
                */
                Arguments.of(
                    StopScenario(
                        forcedStops = listOf(ForcedOpStopLocation(1, Offset(0.0.meters))),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    100.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
                /*
                a --> (forced stop) b --> c
                */
                Arguments.of(
                    StopScenario(
                        forcedStops = listOf(ForcedOpStopLocation(0, Offset(100.0.meters))),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    100.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
                /*
                a --(forced stop)--> b --(forced stop)--> c
                */
                Arguments.of(
                    StopScenario(
                        forcedStops =
                            listOf(
                                ForcedOpStopLocation(0, Offset(50.0.meters)),
                                ForcedOpStopLocation(1, Offset(50.0.meters)),
                            ),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    50.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                                TrainStop(
                                    150.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
                /*
                a --(forced stop)--(forced stop)--> b --> c
                */
                Arguments.of(
                    StopScenario(
                        forcedStops =
                            listOf(
                                ForcedOpStopLocation(0, Offset(50.0.meters)),
                                ForcedOpStopLocation(0, Offset(80.0.meters)),
                            ),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    50.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                                TrainStop(
                                    80.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
                /*
                a --(forced stop == overtake)--> b --> c
                 */
                Arguments.of(
                    StopScenario(
                        forcedStops =
                            listOf(
                                ForcedOpStopLocation(
                                    0,
                                    Offset(50.0.meters),
                                    stepTypes = setOf(StepType.INFRA_FORCED_STOP),
                                ),
                                ForcedOpStopLocation(
                                    0,
                                    Offset(50.0.meters),
                                    stepTypes = setOf(StepType.INFRA_OVERTAKE_STOP),
                                ),
                            ),
                        expectedPathStops =
                            listOf(
                                TrainStop(
                                    50.0,
                                    FORCED_OP_STOP_DURATION.seconds,
                                    SHORT_SLIP_STOP,
                                    setOf(StepType.INFRA_FORCED_STOP),
                                ),
                            ),
                    ),
                ),
            ),
        )

    @ParameterizedTest
    @MethodSource("forcedOpStopsAndInputStopAtSameOffsetParameters")
    fun emptyTimetableWithForcedOpStopAndInputStopAtSameOffset(
        inputStopDuration: Double,
        expectedStopDuration: Double,
        expectedStepTypes: StepType,
    ) {
        /*
        a --(forced op stop / input stop)--> b --> c
         */
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(firstBlock, Offset(50.meters))),
                        duration = inputStopDuration,
                        canBacktrack = true,
                        inputStepIndex = 1,
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(50.meters))),
                        setOf(expectedStepTypes),
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    50.0,
                    expectedStopDuration,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP, expectedStepTypes),
                ),
            ),
        )
    }

    private fun forcedOpStopsAndInputStopAtSameOffsetParameters() =
        listOf(
            // (forced stop > input stop)
            Arguments.of(
                SHORT_STOP_DURATION.seconds,
                FORCED_OP_STOP_DURATION.seconds,
                StepType.INFRA_FORCED_STOP,
            ),
            // (forced stop < input stop)
            Arguments.of(
                LONG_STOP_DURATION.seconds,
                LONG_STOP_DURATION.seconds,
                StepType.INFRA_FORCED_STOP,
            ),
            // (forced stop == input stop)
            Arguments.of(
                FORCED_OP_STOP_DURATION.seconds,
                FORCED_OP_STOP_DURATION.seconds,
                StepType.INFRA_FORCED_STOP,
            ),
            // (overtake > input stop)
            Arguments.of(
                SHORT_STOP_DURATION.seconds,
                FORCED_OP_STOP_DURATION.seconds,
                StepType.INFRA_OVERTAKE_STOP,
            ),
            // (overtake < input stop)
            Arguments.of(
                LONG_STOP_DURATION.seconds,
                LONG_STOP_DURATION.seconds,
                StepType.INFRA_OVERTAKE_STOP,
            ),
            // (overtake == input stop)
            Arguments.of(
                FORCED_OP_STOP_DURATION.seconds,
                FORCED_OP_STOP_DURATION.seconds,
                StepType.INFRA_OVERTAKE_STOP,
            ),
        )

    @ParameterizedTest
    @MethodSource("forcedOpStopsAndInputStep")
    fun emptyTimetableWithForcedOpStopAndInputStep(
        inputStepOffset: Double,
        forcedOpStopType: StepType,
        stepTypes: Set<StepType>,
    ) {
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addStep(
                    ExplorerStep(
                        locations =
                            setOf(BlockLocation(firstBlock, Offset(inputStepOffset.meters))),
                        inputStepIndex = 1,
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(50.meters))),
                        setOf(forcedOpStopType),
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    50.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    stepTypes,
                ),
            ),
        )
    }

    private fun forcedOpStopsAndInputStep() =
        listOf(
            // a --(input waypoint)--(forced stop)--> b --> c
            Arguments.of(
                10.0,
                StepType.INFRA_FORCED_STOP,
                setOf(StepType.INFRA_FORCED_STOP),
            ),
            // a --(input waypoint/forced stop)--> b --> c
            Arguments.of(
                50.0,
                StepType.INFRA_FORCED_STOP,
                setOf(StepType.INPUT_WAYPOINT, StepType.INFRA_FORCED_STOP),
            ),
            // a --(forced stop)--(input waypoint)--> b --> c
            Arguments.of(
                80.0,
                StepType.INFRA_FORCED_STOP,
                setOf(StepType.INFRA_FORCED_STOP),
            ),
            // a --(input waypoint)--(overtake)--> b --> c
            Arguments.of(
                10.0,
                StepType.INFRA_OVERTAKE_STOP,
                setOf(StepType.INFRA_OVERTAKE_STOP),
            ),
            // a --(input waypoint/overtake)--> b --> c
            Arguments.of(
                50.0,
                StepType.INFRA_OVERTAKE_STOP,
                setOf(StepType.INPUT_WAYPOINT, StepType.INFRA_OVERTAKE_STOP),
            ),
            // a --(overtake)--(input waypoint)--> b --> c
            Arguments.of(
                80.0,
                StepType.INFRA_OVERTAKE_STOP,
                setOf(StepType.INFRA_OVERTAKE_STOP),
            ),
        )

    @Test
    fun emptyTimetableWithForcedOpStopAndInputStop() {
        /*
        a --(forced stop)--(input stop)--> b -(input stop)-> c
         */
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(50.meters))),
                        setOf(StepType.INFRA_FORCED_STOP),
                    ),
                )
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(firstBlock, Offset(80.meters))),
                        duration = LONG_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 1,
                    ),
                )
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(secondBlock, Offset(60.meters))),
                        duration = SHORT_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 2,
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    50.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INFRA_FORCED_STOP),
                ),
                TrainStop(
                    80.0,
                    LONG_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP),
                ),
                TrainStop(
                    160.0,
                    SHORT_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP),
                ),
            ),
        )
    }

    @Test
    fun emptyTimetableWithForcedOpStopInputStopAndOvertake() {
        /*
        a --(forced stop)--(input stop)--> b -(input stop)--(overtake)--> c
         */
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(50.meters))),
                        setOf(StepType.INFRA_FORCED_STOP),
                    ),
                )
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(firstBlock, Offset(80.meters))),
                        duration = LONG_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 1,
                    ),
                )
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(secondBlock, Offset(50.meters))),
                        duration = SHORT_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 2,
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(secondBlock, Offset(60.meters))),
                        setOf(StepType.INFRA_OVERTAKE_STOP),
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    50.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INFRA_FORCED_STOP),
                ),
                TrainStop(
                    80.0,
                    LONG_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP),
                ),
                TrainStop(
                    150.0,
                    SHORT_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP),
                ),
                TrainStop(
                    160.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INFRA_OVERTAKE_STOP),
                ),
            ),
        )
    }

    @Test
    fun emptyTimetableWithGeneralStopInputStopAndOvertakeAtSameOffset() {
        /*
        a --(forced stop station == input stop == overtake)--> b --> c
         */
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(firstBlock, Offset(60.meters))),
                        duration = FORCED_OP_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 1,
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(60.meters))),
                        setOf(StepType.INFRA_OVERTAKE_STOP),
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(firstBlock, Offset(60.meters))),
                        setOf(StepType.INFRA_FORCED_STOP),
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    60.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(
                        StepType.INPUT_STOP,
                        StepType.INFRA_FORCED_STOP,
                        StepType.INFRA_OVERTAKE_STOP,
                    ),
                ),
            ),
        )
    }

    @Test
    fun emptyTimetableWithForcedOpStopAtDestination() {
        /*
        a --> b --> c (forced stop)
         */
        val infra = DummyInfra()
        val firstBlock = infra.addBlock("a", "b")
        val secondBlock = infra.addBlock("b", "c")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(firstBlock, Offset(0.meters))))
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(secondBlock, Offset(100.meters))),
                        setOf(StepType.INFRA_FORCED_STOP),
                    ),
                )
                .setEndLocations(
                    setOf(BlockLocation(secondBlock, Offset(100.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(),
        )
    }

    @Test
    fun emptyTimetableWithForcedOpStopAndBacktracking() {
        /*
        a -- (forced stop && backtracking) --> b
         */
        val infra = DummyInfra()
        val ab = infra.addBlock("a", "b")
        val bc = infra.addBlock("b", "c")
        val cb = infra.addBlock("c2", "b2", oppositeOf = bc)
        val ba = infra.addBlock("b2", "a2", oppositeOf = ab)
        val res =
            STDCMPathfindingBuilder()
                .setRollingStocks(listOf(VERY_SHORT_FAST_TRAIN))
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(ab, Offset(30.meters))))
                .addStep(
                    ExplorerStep(
                        locations =
                            setOf(
                                BlockLocation(bc, Offset(50.meters)),
                                BlockLocation(cb, Offset(50.meters)),
                            ),
                        duration = SHORT_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 1,
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(setOf(BlockLocation(bc, Offset(50.meters)))),
                )
                .setEndLocations(
                    setOf(BlockLocation(ba, Offset(20.meters))),
                )
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        Assertions.assertTrue(res.backtrackIndexes.size == 1 && res.backtrackIndexes[0] == 1)
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    120.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP, StepType.INFRA_FORCED_STOP),
                ),
            ),
        )
    }

    @ParameterizedTest
    @MethodSource("forcedOpStopOnInputWaypointParameters")
    fun emptyTimetableWithForcedOpStopOnInputWaypoint(
        startOffset: Double,
        waypointOffset: Double?,
        expectedStopPositions: List<Double>,
    ) {
        /*
        a --> b
           ^
         forced
          50m
         */
        val infra = DummyInfra()
        val block = infra.addBlock("a", "b")
        val builder =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(block, Offset(startOffset.meters))))
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(setOf(BlockLocation(block, Offset(50.meters)))),
                )
        if (waypointOffset != null)
            builder.addStep(
                ExplorerStep(
                    setOf(BlockLocation(block, Offset(waypointOffset.meters))),
                    inputStepIndex = 1,
                ),
            )
        val res =
            builder.setEndLocations(setOf(BlockLocation(block, Offset(100.meters)))).run()
                as STDCMCompleteResult
        assertEquals(expectedStopPositions, res.stopResults.map { it.position })
    }

    private fun forcedOpStopOnInputWaypointParameters() =
        listOf(
            // Forced stop on the origin: no stop expected
            Arguments.of(50.0, null, listOf<Double>()),
            // Forced stop on a waypoint: the train must stop there
            Arguments.of(0.0, 50.0, listOf(50.0)),
        )

    @Test
    fun emptyTimetableConsecutiveStepsOnSameOp() {
        val infra = DummyInfra()
        val block = infra.addBlock("a", "b")
        val res =
            STDCMPathfindingBuilder()
                .setInfra(infra.fullInfra())
                .setStartLocations(setOf(BlockLocation(block, Offset(0.meters))))
                // The 2 following forced op stops should be merged since they have the same OP:
                // only the first one should be kept.
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(block, Offset(10.meters))),
                        opIds = setOf("op1"),
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(block, Offset(20.meters))),
                        opIds = setOf("op1"),
                    ),
                )
                // The 3 following steps should be merged since they have the same OP: the location
                // of the input step takes precedence.
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(block, Offset(30.meters))),
                        opIds = setOf("same_op"),
                    ),
                )
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(block, Offset(40.meters))),
                        duration = SHORT_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 1,
                        opIds = setOf("same_op", "different_op"),
                    ),
                )
                .addForcedOpStop(
                    createForcedOpStopExplorerStep(
                        setOf(BlockLocation(block, Offset(50.meters))),
                        opIds = setOf("same_op"),
                    ),
                )
                // This step has the same op as the previous steps, but is another input: it should
                // not be merged with the previous steps.
                .addStep(
                    ExplorerStep(
                        locations = setOf(BlockLocation(block, Offset(60.meters))),
                        duration = LONG_STOP_DURATION.seconds,
                        canBacktrack = true,
                        inputStepIndex = 2,
                        opIds = setOf("same_op"),
                    ),
                )
                .setEndLocations(setOf(BlockLocation(block, Offset(100.meters))))
                .run()!!
        Assertions.assertTrue(res is STDCMCompleteResult)
        val resSuccess = res as STDCMCompleteResult
        checkStop(
            resSuccess,
            listOf(
                TrainStop(
                    10.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INFRA_FORCED_STOP),
                ),
                TrainStop(
                    40.0,
                    FORCED_OP_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP, StepType.INFRA_FORCED_STOP),
                ),
                TrainStop(
                    60.0,
                    LONG_STOP_DURATION.seconds,
                    SHORT_SLIP_STOP,
                    setOf(StepType.INPUT_STOP),
                ),
            ),
        )
    }

    private fun createForcedOpStopExplorerStep(
        blockLocations: Set<BlockLocation>,
        stepTypes: Set<StepType> = setOf(StepType.INFRA_FORCED_STOP),
        opIds: Set<String> = setOf(),
    ): ExplorerStep {
        return ExplorerStep(
            blockLocations,
            FORCED_OP_STOP_DURATION.seconds,
            stepTypes = stepTypes,
            opIds = opIds,
        )
    }
}
