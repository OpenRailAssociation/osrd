package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope_sim.IntegrationStep.Companion.fromNaiveStep
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class IntegrationStepTest {
    @Test
    fun negativeSpeedForward() {
        val initialTimeDelta = 1
        val startSpeed = 1
        val acceleration = -2
        val directionSign = 1
        val endSpeed = startSpeed + initialTimeDelta * acceleration * directionSign
        val initialPositionDelta =
            (directionSign *
                (startSpeed * initialTimeDelta +
                    0.5 * acceleration * initialTimeDelta * initialTimeDelta))
        val step =
            fromNaiveStep(
                initialTimeDelta.toDouble(),
                initialPositionDelta,
                startSpeed.toDouble(),
                endSpeed.toDouble(),
                acceleration.toDouble(),
                directionSign.toDouble(),
            )
        Assertions.assertEquals(0.0, step.endSpeed)
        val expectedEndSpeed =
            step.startSpeed + step.timeDelta * step.acceleration * step.directionSign
        Assertions.assertEquals(step.endSpeed, expectedEndSpeed)
        Assertions.assertTrue(step.timeDelta < initialTimeDelta)
        Assertions.assertTrue(directionSign * step.positionDelta > 0)
    }

    @Test
    fun negativeSpeedBackward() {
        val initialTimeDelta = 1
        val startSpeed = 1
        val acceleration = 2
        val directionSign = -1
        val endSpeed = startSpeed + initialTimeDelta * acceleration * directionSign
        val initialPositionDelta =
            (directionSign *
                (startSpeed * initialTimeDelta +
                    0.5 * acceleration * initialTimeDelta * initialTimeDelta))
        val step =
            fromNaiveStep(
                initialTimeDelta.toDouble(),
                initialPositionDelta,
                startSpeed.toDouble(),
                endSpeed.toDouble(),
                acceleration.toDouble(),
                directionSign.toDouble(),
            )
        Assertions.assertEquals(0.0, step.endSpeed)
        val expectedEndSpeed =
            step.startSpeed + step.timeDelta * step.acceleration * step.directionSign
        Assertions.assertEquals(step.endSpeed, expectedEndSpeed)
        Assertions.assertTrue(step.timeDelta < initialTimeDelta)
        Assertions.assertTrue(directionSign * step.positionDelta > 0)
    }
}
