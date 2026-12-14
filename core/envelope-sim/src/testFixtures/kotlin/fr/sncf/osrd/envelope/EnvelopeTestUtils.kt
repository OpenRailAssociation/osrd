package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.part.ConstrainedEnvelopePartBuilder
import fr.sncf.osrd.envelope.part.EnvelopePart
import fr.sncf.osrd.envelope.part.EnvelopePartBuilder
import fr.sncf.osrd.envelope.part.constraints.EnvelopeConstraint
import fr.sncf.osrd.envelope.part.constraints.EnvelopePartConstraintType
import fr.sncf.osrd.envelope.part.constraints.SpeedConstraint
import fr.sncf.osrd.envelope_sim.EnvelopeProfile
import fr.sncf.osrd.utils.SelfTypeHolder
import fr.sncf.osrd.utils.areSpeedsEqual
import org.junit.jupiter.api.Assertions

object EnvelopeTestUtils {
    fun buildContinuous(
        cursor: EnvelopeCursor,
        attrs: Iterable<SelfTypeHolder>,
        positions: DoubleArray,
        speeds: DoubleArray,
        isBackward: Boolean,
    ): EnvelopePart {
        val lastIndex = positions.size - 1
        val direction = (if (isBackward) -1 else 1).toDouble()
        val partBuilder = EnvelopePartBuilder()
        partBuilder.setAttrs(attrs)
        if (!isBackward) {
            cursor.findPosition(positions[0])

            val overlayBuilder =
                ConstrainedEnvelopePartBuilder(
                    partBuilder,
                    SpeedConstraint(0.0, EnvelopePartConstraintType.FLOOR),
                    EnvelopeConstraint(cursor.envelope, EnvelopePartConstraintType.CEILING),
                )
            Assertions.assertTrue(
                overlayBuilder.initEnvelopePart(cursor.getPosition(), cursor.getSpeed(), direction),
            )

            for (i in 1..<positions.size - 1) Assertions.assertTrue(
                overlayBuilder.addStep(positions[i], speeds[i]),
            )
            Assertions.assertFalse(overlayBuilder.addStep(positions[lastIndex], speeds[lastIndex]))
            cursor.findPosition(overlayBuilder.lastPos)
        } else {
            cursor.findPosition(positions[lastIndex])
            val overlayBuilder =
                ConstrainedEnvelopePartBuilder(
                    partBuilder,
                    SpeedConstraint(0.0, EnvelopePartConstraintType.FLOOR),
                    EnvelopeConstraint(cursor.envelope, EnvelopePartConstraintType.CEILING),
                )
            Assertions.assertTrue(
                overlayBuilder.initEnvelopePart(cursor.getPosition(), cursor.getSpeed(), direction),
            )

            for (i in lastIndex - 1 downTo 1) Assertions.assertTrue(
                overlayBuilder.addStep(positions[i], speeds[i]),
            )
            Assertions.assertFalse(overlayBuilder.addStep(positions[0], speeds[0]))
            cursor.findPosition(overlayBuilder.lastPos)
        }
        return partBuilder.build()
    }

    @JvmOverloads
    fun assertEquals(expected: EnvelopePart, actual: EnvelopePart, delta: Double = 0.01) {
        Assertions.assertEquals(expected.getAttrs(), actual.getAttrs())

        Assertions.assertArrayEquals(
            expected.getPositions().toDoubleArray(),
            actual.getPositions().toDoubleArray(),
            delta,
        )
        Assertions.assertArrayEquals(
            expected.getSpeeds().toDoubleArray(),
            actual.getSpeeds().toDoubleArray(),
            delta,
        )
        Assertions.assertArrayEquals(
            expected.getTimeDeltas().toDoubleArray(),
            actual.getTimeDeltas().toDoubleArray(),
            delta,
        )
        Assertions.assertEquals(expected.maxSpeed, actual.maxSpeed, delta)
        Assertions.assertEquals(expected.minSpeed, actual.minSpeed, delta)
    }

    /** Asserts that the envelopes are equals, with a delta tolerance when comparing speeds */
    fun assertEquals(expected: Envelope, actual: Envelope, delta: Double) {
        Assertions.assertEquals(expected.size(), actual.size())
        Assertions.assertEquals(expected.continuous, actual.continuous)
        Assertions.assertEquals(expected.maxSpeed, actual.maxSpeed, delta)
        Assertions.assertEquals(expected.minSpeed, actual.minSpeed, delta)
        for (i in 0..<expected.size()) assertEquals(expected.get(i), actual.get(i), delta)
    }

    /** Asserts that the envelopes are equals, with a 0.01 tolerance when comparing speeds */
    fun assertEquals(expected: Envelope, actual: Envelope) {
        assertEquals(expected, actual, 0.01)
    }

    /** Creates a flat envelope part */
    fun makeFlatPart(
        attr: SelfTypeHolder,
        beginPos: Double,
        endPos: Double,
        speed: Double,
    ): EnvelopePart {
        return makeFlatPart(listOf(attr, EnvelopeProfile.CONSTANT_SPEED), beginPos, endPos, speed)
    }

    /** Creates a flat envelope part */
    fun makeFlatPart(
        attrs: Iterable<SelfTypeHolder>,
        beginPos: Double,
        endPos: Double,
        speed: Double,
    ): EnvelopePart {
        return EnvelopePart.generateTimes(
            attrs,
            doubleArrayOf(beginPos, endPos),
            doubleArrayOf(speed, speed),
        )
    }

    /** Creates an envelope part by generating step times from speeds and positions */
    @JvmStatic
    fun generateTimes(positions: DoubleArray, speeds: DoubleArray): EnvelopePart {
        // Input a default compulsory EnvelopeProfile attribute. This is not physically correct in
        // some cases. If so,
        // use generateTimes with attributes argument.
        var envelopeProfile = EnvelopeProfile.BRAKING
        if (areSpeedsEqual(speeds[0], speeds[speeds.size - 1])) {
            envelopeProfile = EnvelopeProfile.CONSTANT_SPEED
        } else if (speeds[0] < speeds[speeds.size - 1]) {
            envelopeProfile = EnvelopeProfile.ACCELERATING
        }
        return EnvelopePart.generateTimes(listOf(envelopeProfile), positions, speeds)
    }

    enum class TestAttr : SelfTypeHolder {
        A,
        B,
        C;

        override val selfType: Class<out SelfTypeHolder>
            get() = TestAttr::class.java
    }
}
