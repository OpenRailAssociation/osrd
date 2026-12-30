package fr.sncf.osrd.train

import fr.sncf.osrd.envelope_sim.Comfort
import fr.sncf.osrd.envelope_sim.SimpleRollingStock.Companion.createEffortSpeedCurve
import fr.sncf.osrd.envelope_sim.SimpleRollingStock.CurveShape
import fr.sncf.osrd.envelope_sim.etcs.EtcsBrakeParams
import fr.sncf.osrd.envelope_sim.etcs.EtcsBrakeParams.SpeedIntervalValueCurve
import fr.sncf.osrd.railjson.schema.rollingstock.RJSLoadingGaugeType
import fr.sncf.osrd.train.RollingStock.ConditionalEffortCurve
import fr.sncf.osrd.train.RollingStock.EffortCurveConditions
import fr.sncf.osrd.train.RollingStock.ModeEffortCurves
import fr.sncf.osrd.utils.units.Distance
import fr.sncf.osrd.utils.units.Length
import fr.sncf.osrd.utils.units.meters

object TestTrains {
    const val MAX_SPEED = 300 / 3.6

    private const val TRAIN_MASS = 850000.0 // in kilos

    private val linearModeEffortCurves =
        createModeEffortCurves(MAX_SPEED, CurveShape.LINEAR, mapOf("thermal" to listOf()))

    private val complexModeEffortCurves =
        createModeEffortCurves(
            MAX_SPEED,
            CurveShape.LINEAR,
            mapOf(
                "thermal" to
                    listOf(
                        EffortCurveConditions(Comfort.AIR_CONDITIONING, null, null),
                        EffortCurveConditions(Comfort.HEATING, null, null),
                    ),
                "1500V" to listOf(),
                "25000V" to
                    listOf(Comfort.STANDARD, Comfort.AIR_CONDITIONING, Comfort.HEATING).flatMap {
                        comfort ->
                        listOf("25000V", "22500V", "20000V", null).flatMap { profile ->
                            listOf("Restrict1", "Restrict2", null).map { restriction ->
                                EffortCurveConditions(comfort, profile, restriction)
                            }
                        }
                    },
            ),
        )

    val VERY_SHORT_FAST_TRAIN = buildTrain(length = 1.meters)

    val VERY_LONG_FAST_TRAIN = buildTrain(length = 100_000.meters)

    val REALISTIC_FAST_TRAIN =
        buildTrain(
            id = "realistic fast train",
            modes = complexModeEffortCurves,
            basePowerClass = "5",
            powerRestrictions = mapOf("Restrict1" to "4", "Restrict2" to "3"),
        )

    val REALISTIC_ETCS_FAST_TRAIN =
        buildTrain(
            id = "realistic ETCS fast train",
            etcsBrakeParams =
                EtcsBrakeParams(
                    SpeedIntervalValueCurve(
                        doubleArrayOf(8.333333, 16.666667, 55.555556, 61.111111),
                        doubleArrayOf(1.11, 1.25, 1.34, 1.17, 0.94),
                    ),
                    SpeedIntervalValueCurve(
                        doubleArrayOf(8.333333, 16.666667, 55.555556, 61.111111),
                        doubleArrayOf(0.74, 0.833333, 0.983333, 0.78, 0.626667),
                    ),
                    SpeedIntervalValueCurve(doubleArrayOf(61.111111), doubleArrayOf(0.6, 0.35)),
                    SpeedIntervalValueCurve(
                        doubleArrayOf(8.333333, 61.111111),
                        doubleArrayOf(0.72, 0.69, 0.7),
                    ),
                    SpeedIntervalValueCurve(doubleArrayOf(), doubleArrayOf(0.89)),
                    SpeedIntervalValueCurve(doubleArrayOf(), doubleArrayOf(6.74e-3)),
                    SpeedIntervalValueCurve(doubleArrayOf(), doubleArrayOf(1.74e-3)),
                    1.0,
                    2.0,
                    2.0,
                    2.5,
                ),
            modes = complexModeEffortCurves,
            basePowerClass = "5",
            powerRestrictions = mapOf("Restrict1" to "4", "Restrict2" to "3"),
            supportedSignalingSystems = arrayOf("BAL", "BAPR", "TVM300", "TVM430", "ETCS_LEVEL2"),
        )

    val REALISTIC_FAST_TRAIN_MAX_DEC_TYPE = buildTrain(constGamma = 0.95)

    val FAST_TRAIN_LARGE_GAUGE = buildTrain(loadingGaugeType = RJSLoadingGaugeType.GC)

    val FAST_ELECTRIC_TRAIN =
        buildTrain(
            id = "fast electric train",
            modes =
                createModeEffortCurves(MAX_SPEED, CurveShape.LINEAR, mapOf("25000V" to listOf())),
            defaultMode = "25000V",
        )

    val CONSTANT_POWER_TRAIN =
        buildTrain(
            modes =
                createModeEffortCurves(
                    MAX_SPEED,
                    CurveShape.HYPERBOLIC,
                    mapOf("thermal" to listOf()),
                ),
        )

    val TRAIN_WITHOUT_TVM =
        buildTrain(
            id = "train without tvm",
            length = 100.meters,
            maxSpeed = 44.0,
            startUpTime = 20.0,
            modes =
                createModeEffortCurves(44.0, CurveShape.HYPERBOLIC, mapOf("thermal" to listOf())),
            supportedSignalingSystems = arrayOf("BAL", "BAPR"),
        )

    private fun buildTrain(
        id: String = "fast train",
        length: Distance = 400.meters,
        maxSpeed: Double = MAX_SPEED,
        startUpTime: Double = 30.0,
        constGamma: Double = 0.5,
        etcsBrakeParams: EtcsBrakeParams? = null,
        loadingGaugeType: RJSLoadingGaugeType = RJSLoadingGaugeType.G1,
        modes: Map<String, ModeEffortCurves> = linearModeEffortCurves,
        defaultMode: String = "thermal",
        basePowerClass: String = "1",
        powerRestrictions: Map<String, String> = mapOf(),
        supportedSignalingSystems: Array<String> = arrayOf("BAL", "BAPR", "TVM300", "TVM430"),
    ) =
        RollingStock(
            id = id,
            length = Length(length),
            mass = TRAIN_MASS,
            inertiaCoefficient = 1.05,
            A = (0.65 * TRAIN_MASS) / 100,
            B = ((0.008 * TRAIN_MASS) / 100) * 3.6,
            C = (((0.00012 * TRAIN_MASS) / 100) * 3.6) * 3.6,
            maxSpeed = maxSpeed,
            startUpTime = startUpTime,
            startUpAcceleration = 0.05,
            comfortAcceleration = 0.25,
            constGamma = constGamma,
            optionalEtcsBrakeParams = etcsBrakeParams,
            loadingGaugeType = loadingGaugeType,
            modes = modes,
            defaultMode = defaultMode,
            basePowerClass = basePowerClass,
            powerRestrictions = powerRestrictions,
            supportedSignalingSystems = supportedSignalingSystems,
        )

    private fun createModeEffortCurves(
        maxSpeed: Double,
        curveShape: CurveShape,
        effortCurveConditions: Map<String, List<EffortCurveConditions>>,
    ): Map<String, ModeEffortCurves> = effortCurveConditions.mapValues { (mode, conditions) ->
        val modeSpeed =
            when (mode) {
                "thermal" -> maxSpeed * 0.92
                "1500V" -> maxSpeed * 0.82
                else -> maxSpeed
            }
        val conditionalCurves = conditions.map { condition ->
            var speed = modeSpeed
            when (condition.comfort) {
                Comfort.HEATING -> speed *= 0.91
                Comfort.AIR_CONDITIONING -> speed *= 0.81
                else -> {}
            }
            when (condition.electricalProfile) {
                "22500V" -> speed *= 0.9
                "20000V" -> speed *= 0.8
            }
            when (condition.powerRestriction) {
                "Restrict1" -> speed *= 0.89
                "Restrict2" -> speed *= 0.79
            }
            ConditionalEffortCurve(condition, createEffortSpeedCurve(speed, curveShape))
        }
        ModeEffortCurves(
            isElectric = mode != "thermal",
            defaultCurve = createEffortSpeedCurve(modeSpeed, curveShape),
            curves = conditionalCurves.toTypedArray(),
        )
    }
}
