package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.Envelope.Companion.make
import fr.sncf.osrd.envelope.EnvelopeSpeedCap.from
import fr.sncf.osrd.envelope.part.EnvelopePart.Companion.generateTimes
import fr.sncf.osrd.envelope_sim.EnvelopeProfile
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class EnvelopeSpeedCapTest {
    @Test
    fun testSimpleCap() {
        val inputEnvelope =
            make(
                generateTimes(
                    listOf(EnvelopeProfile.COASTING),
                    doubleArrayOf(0.0, 2.0, 4.0),
                    doubleArrayOf(0.0, 2.0, 0.0),
                ),
            )
        val cappedEnvelope = from(inputEnvelope, mutableListOf(), 1.0)

        val expectedEnvelope =
            make(
                generateTimes(
                    listOf(EnvelopeProfile.COASTING),
                    doubleArrayOf(0.0, 0.5),
                    doubleArrayOf(0.0, 1.0),
                ),
                generateTimes(
                    listOf(EnvelopeProfile.CONSTANT_SPEED),
                    doubleArrayOf(0.5, 3.5),
                    doubleArrayOf(1.0, 1.0),
                ),
                generateTimes(
                    listOf(EnvelopeProfile.COASTING),
                    doubleArrayOf(3.5, 4.0),
                    doubleArrayOf(1.0, 0.0),
                ),
            )
        Assertions.assertEquals(
            inputEnvelope.interpolateSpeed(0.5),
            expectedEnvelope.interpolateSpeed(0.5),
        )
        EnvelopeTestUtils.assertEquals(expectedEnvelope, cappedEnvelope)

        // add a cap at 1.5, then a cap at 1, and ensure both are the same
        var doubleCappedEnvelope = from(inputEnvelope, mutableListOf(), 1.5)
        doubleCappedEnvelope = from(doubleCappedEnvelope, mutableListOf(), 1.0)
        EnvelopeTestUtils.assertEquals(doubleCappedEnvelope, cappedEnvelope)
    }

    @Test
    fun testFlatCap() {
        val inputEnvelope =
            make(EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(2.0, 2.0)))
        val cappedEnvelope = from(inputEnvelope, mutableListOf(), 1.0)

        val expectedEnvelope =
            make(EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(1.0, 1.0)))
        EnvelopeTestUtils.assertEquals(expectedEnvelope, cappedEnvelope)
    }

    @Test
    fun testOpenEndCap() {
        val envelope =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(0.0, 2.0),
                    doubleArrayOf(0.0, 2.0),
                ), // this part should be completely hidden away
                EnvelopeTestUtils.generateTimes(doubleArrayOf(2.0, 4.0), doubleArrayOf(2.0, 2.0)),
            )
        val cappedEnvelope = from(envelope, mutableListOf(), 1.0)

        val expectedEnvelope =
            make(
                EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 0.5), doubleArrayOf(0.0, 1.0)),
                EnvelopeTestUtils.generateTimes(doubleArrayOf(0.5, 4.0), doubleArrayOf(1.0, 1.0)),
            )
        EnvelopeTestUtils.assertEquals(cappedEnvelope, expectedEnvelope)
    }

    @Test
    fun testOpenBeginCap() {
        val envelope =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(0.0, 2.0),
                    doubleArrayOf(2.0, 2.0),
                ), // this part should be completely hidden away
                EnvelopeTestUtils.generateTimes(doubleArrayOf(2.0, 4.0), doubleArrayOf(2.0, 0.0)),
            )
        val cappedEnvelope = from(envelope, mutableListOf(), 1.0)
        val expectedEnvelope =
            make(
                EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 3.5), doubleArrayOf(1.0, 1.0)),
                EnvelopeTestUtils.generateTimes(doubleArrayOf(3.5, 4.0), doubleArrayOf(1.0, 0.0)),
            )
        EnvelopeTestUtils.assertEquals(cappedEnvelope, expectedEnvelope)
    }

    @Test
    fun testMultipleCaps() {
        val envelope =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(0.0, 2.0, 4.0),
                    doubleArrayOf(2.0, 0.0, 2.0),
                ),
            )
        val cappedEnvelope = from(envelope, mutableListOf(), 1.0)

        val expectedEnvelope =
            make(
                EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.5), doubleArrayOf(1.0, 1.0)),
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(1.5, 2.0, 2.5),
                    doubleArrayOf(1.0, 0.0, 1.0),
                ),
                EnvelopeTestUtils.generateTimes(doubleArrayOf(2.5, 4.0), doubleArrayOf(1.0, 1.0)),
            )
        EnvelopeTestUtils.assertEquals(cappedEnvelope, expectedEnvelope)
    }
}
