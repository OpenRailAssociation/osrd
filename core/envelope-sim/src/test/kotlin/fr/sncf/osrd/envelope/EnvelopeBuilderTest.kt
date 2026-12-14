package fr.sncf.osrd.envelope

import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class EnvelopeBuilderTest {
    @Test
    fun testEnvelopeBuilder() {
        val builder = EnvelopeBuilder()
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(10.0, 20.0)),
        )
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(1.0, 2.0), doubleArrayOf(20.0, 30.0)),
        )
        val env = builder.build()
        Assertions.assertTrue(env.continuous)
    }

    @Test
    fun testEnvelopeBuilderEpsilonSpeedContinuity() {
        // One example is that allowance can generate rounding errors
        val builder = EnvelopeBuilder()
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(10.0, 20.0)),
        )
        builder.addPart(
            EnvelopeTestUtils.generateTimes(
                doubleArrayOf(1.0, 2.0),
                doubleArrayOf(20.0000001, 30.0),
            ),
        )
        val env = builder.build()
        Assertions.assertTrue(env.continuous)
    }

    @Test
    fun testEnvelopeBuilderEpsilonSpeedDiscontinuity() {
        val builder = EnvelopeBuilder()
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(10.0, 20.0)),
        )
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(1.0, 2.0), doubleArrayOf(20.001, 30.0)),
        )
        val env = builder.build()
        Assertions.assertFalse(env.continuous)
    }

    @Test
    fun testEnvelopeBuilderReversed() {
        val builder = EnvelopeBuilder()
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(1.0, 2.0), doubleArrayOf(20.0, 30.0)),
        )
        builder.addPart(
            EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(10.0, 20.0)),
        )
        builder.reverse()
        val env = builder.build()
        Assertions.assertTrue(env.continuous)
    }
}
