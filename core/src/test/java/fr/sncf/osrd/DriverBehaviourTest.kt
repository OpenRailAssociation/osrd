package fr.sncf.osrd

import fr.sncf.osrd.envelope_sim_infra.computeMRSP
import fr.sncf.osrd.path.implementations.buildTrainPathFromBlocks
import fr.sncf.osrd.path.interfaces.PhysicsPath
import fr.sncf.osrd.train.TestTrains
import fr.sncf.osrd.utils.DummyInfra
import fr.sncf.osrd.utils.OffsetRangeMap
import fr.sncf.osrd.utils.offsetRangeMapOf
import fr.sncf.osrd.utils.units.Offset
import fr.sncf.osrd.utils.units.meters
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class DriverBehaviourTest {
    @Test
    fun mrspWithDriverBehaviour() {
        val infra = DummyInfra()
        val blocks =
            listOf(
                infra.addBlock("a", "b", 100.meters, 20.0),
                infra.addBlock("b", "c", 100.meters, 10.0),
                infra.addBlock("c", "d", 100.meters, 20.0),
            )
        val path = buildTrainPathFromBlocks(infra, infra, blocks, listOf(), routes = listOf())
        val testRollingStock = TestTrains.VERY_SHORT_FAST_TRAIN
        val driverBehaviour = DriverBehaviour(2.0, 3.0)
        var mrsp = computeMRSP(path, testRollingStock, true, null, null)
        mrsp =
            driverBehaviour.applyToMRSP(
                mrsp,
                offsetRangeMapOf(
                    OffsetRangeMap.RangeMapEntry(
                        Offset<PhysicsPath>(0.meters),
                        Offset(path.getLength().distance),
                        "BAL",
                    ),
                ),
            )
        Assertions.assertEquals(20.0, mrsp.interpolateSpeedRightDir(0.0, 1.0))
        Assertions.assertEquals(10.0, mrsp.interpolateSpeedRightDir((100 - 3).toDouble(), 1.0))
        Assertions.assertEquals(
            20.0,
            mrsp.interpolateSpeedRightDir(200 + 2 + testRollingStock.length.meters, 1.0),
        )
    }
}
