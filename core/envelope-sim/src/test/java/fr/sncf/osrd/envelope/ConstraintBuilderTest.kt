package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.Envelope.Companion.make
import fr.sncf.osrd.envelope.EnvelopeTestUtils.TestAttr
import fr.sncf.osrd.envelope.part.ConstrainedEnvelopePartBuilder
import fr.sncf.osrd.envelope.part.EnvelopePartBuilder
import fr.sncf.osrd.envelope.part.EnvelopePartConsumer
import fr.sncf.osrd.envelope.part.constraints.EnvelopeConstraint
import fr.sncf.osrd.envelope.part.constraints.EnvelopePartConstraintType
import fr.sncf.osrd.envelope.part.constraints.PositionConstraint
import fr.sncf.osrd.envelope.part.constraints.SpeedConstraint
import fr.sncf.osrd.envelope_sim.EnvelopeProfile
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class ConstraintBuilderTest {
    // 7    |           x           | <--------- Position Constraints
    // 6             x     x        |
    // 5 ...|.. ..x...........x.. ..|..... <---- Speed Ceiling
    // 4    |  x                 x  |
    // 3    x                       x <--------- Envelope Ceiling
    // 2 x  |           o           |  x
    // 1    |        o     o <------------------ Envelope Floor
    // 0 o__|_____o___________o_____|__o__ <---- Speed Floor
    //   0  1  2  3  4  5  6  7  8  9  10
    private fun wrap(sink: EnvelopePartConsumer): ConstrainedEnvelopePartBuilder {
        val envelopeFloor =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(0.0, 3.0, 4.0, 5.0, 6.0, 7.0, 10.0),
                    doubleArrayOf(0.0, 0.0, 1.0, 2.0, 1.0, 0.0, 0.0),
                ),
            )
        val envelopeCeiling =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0),
                    doubleArrayOf(2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0),
                ),
            )
        return ConstrainedEnvelopePartBuilder(
            sink,
            SpeedConstraint(0.0, EnvelopePartConstraintType.FLOOR),
            SpeedConstraint(5.0, EnvelopePartConstraintType.CEILING),
            EnvelopeConstraint(envelopeFloor, EnvelopePartConstraintType.FLOOR),
            EnvelopeConstraint(envelopeCeiling, EnvelopePartConstraintType.CEILING),
            PositionConstraint(1.0, 9.0),
        )
    }

    @Test
    fun testAttrs() {
        val partBuilder = EnvelopePartBuilder()
        val builder = wrap(partBuilder)
        builder.setAttrs(listOf(TestAttr.A))
        builder.setAttr(TestAttr.B)
        builder.setAttr(EnvelopeProfile.ACCELERATING)
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertFalse(builder.addStep(5.0, 1.0))
        val part = partBuilder.build()
        Assertions.assertEquals(TestAttr.B, part.getAttr(TestAttr::class.java))
    }

    @Test
    fun testSpeedFloorConstraint() {
        val builder = wrap(NullEnvelopePartConsumer())
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertTrue(builder.addStep(2.5, 1.0))
        Assertions.assertFalse(builder.addStep(3.0, 0.0))
        Assertions.assertEquals(0, builder.lastIntersection)
    }

    @Test
    fun testSpeedCeilingConstraint() {
        val builder = wrap(NullEnvelopePartConsumer())
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertTrue(builder.addStep(5.0, 3.0))
        Assertions.assertFalse(builder.addStep(5.5, 6.0))
        Assertions.assertEquals(1, builder.lastIntersection)
    }

    @Test
    fun testSpeedMaintainConstraint() {
        val partBuilder = EnvelopePartBuilder()
        val constraint = SpeedConstraint(2.0, EnvelopePartConstraintType.EQUAL)
        val builder = ConstrainedEnvelopePartBuilder(partBuilder, constraint)
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 2.0, 1.0))
        Assertions.assertTrue(builder.addStep(2.5, 2.0))
        Assertions.assertFalse(builder.addStep(3.0, 1.0))
        builder.lastIntersection = -1
        Assertions.assertFalse(builder.addStep(3.0, 3.0))
        Assertions.assertEquals(0, builder.lastIntersection)
    }

    @Test
    fun testNoConstraint() {
        val partBuilder = EnvelopePartBuilder()
        val builder = ConstrainedEnvelopePartBuilder(partBuilder)
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 2.0, 1.0))
        Assertions.assertTrue(builder.addStep(2.5, 2.0))
    }

    @Test
    fun testEnvelopeFloor() {
        val builder = wrap(NullEnvelopePartConsumer())
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertTrue(builder.addStep(3.0, 1.0))
        Assertions.assertFalse(builder.addStep(5.0, 1.0))
        Assertions.assertEquals(2, builder.lastIntersection)
        builder.lastIntersection = -1
        Assertions.assertFalse(builder.initEnvelopePart(-1.0, 0.0, 1.0))
        Assertions.assertFalse(builder.initEnvelopePart(11.0, 0.0, 1.0))
    }

    @Test
    fun testEnvelopeCeiling() {
        val builder = wrap(NullEnvelopePartConsumer())
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertTrue(builder.addStep(3.0, 1.0))
        Assertions.assertFalse(builder.addStep(8.0, 5.0))
        Assertions.assertEquals(3, builder.lastIntersection)
        Assertions.assertFalse(builder.initEnvelopePart(-1.0, 0.0, 1.0))
        Assertions.assertFalse(builder.initEnvelopePart(11.0, 0.0, 1.0))
    }

    @Test
    fun testPositionConstraint() {
        val builder = wrap(NullEnvelopePartConsumer())
        Assertions.assertTrue(builder.initEnvelopePart(2.0, 0.0, 1.0))
        Assertions.assertTrue(builder.addStep(5.0, 4.0))
        Assertions.assertFalse(builder.addStep(9.1, 0.5))
        Assertions.assertEquals(4, builder.lastIntersection)
    }
}
