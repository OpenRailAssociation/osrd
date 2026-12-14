package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.part.EnvelopePart
import fr.sncf.osrd.utils.areSpeedsEqual
import org.junit.jupiter.api.Assertions

enum class EnvelopeShape {
    INCREASING,
    DECREASING,
    CONSTANT;

    companion object {
        /** Gets the shape of a given step */
        fun fromStep(part: EnvelopePart, stepIndex: Int): EnvelopeShape {
            val beginSpeed = part.getBeginSpeed(stepIndex)
            val endSpeed = part.getEndSpeed(stepIndex)
            if (areSpeedsEqual(beginSpeed, endSpeed)) return EnvelopeShape.CONSTANT
            else if (beginSpeed < endSpeed) return EnvelopeShape.INCREASING
            return EnvelopeShape.DECREASING
        }

        /** Gets the sequence of envelope shape changes inside an envelope part */
        fun getPhases(part: EnvelopePart): Array<EnvelopeShape?> {
            val phases = ArrayList<EnvelopeShape?>()
            var prevShape: EnvelopeShape? = null
            for (i in 0..<part.stepCount()) {
                val stepShape: EnvelopeShape = fromStep(part, i)
                if (stepShape == prevShape) continue
                phases.add(stepShape)
                prevShape = stepShape
            }
            return phases.toTypedArray<EnvelopeShape?>()
        }

        /** Checks whether an envelope parts matches a given sequence of shape changes */
        fun check(part: EnvelopePart, vararg expectedPhases: EnvelopeShape?) {
            val partPhases: Array<EnvelopeShape?> = getPhases(part)
            Assertions.assertEquals(expectedPhases.size, partPhases.size)
            for (i in expectedPhases.indices) {
                val expectedPhase: EnvelopeShape? = expectedPhases[i]
                if (expectedPhase == null) continue
                Assertions.assertEquals(expectedPhase, partPhases[i])
            }
        }

        /** Checks whether an envelope part consistently has the same shape */
        fun check(part: EnvelopePart, expectedPhase: EnvelopeShape?) {
            val partPhases: Array<EnvelopeShape?> = getPhases(part)
            Assertions.assertEquals(1, partPhases.size)
            Assertions.assertEquals(expectedPhase, partPhases[0])
        }

        /**
         * Checks whether an envelope follows a given shape, where envelope parts can have internal
         * shape changes
         */
        fun check(envelope: Envelope, expectedPhases: Array<Array<EnvelopeShape?>?>) {
            Assertions.assertEquals(expectedPhases.size, envelope.size())
            for (i in expectedPhases.indices) EnvelopeShape.Companion.check(
                envelope.get(i),
                *expectedPhases[i]!!,
            )
        }

        /**
         * Checks whether an envelope follows a given shape, where envelope parts cannot have
         * internal shape changes
         */
        fun check(envelope: Envelope, vararg expectedPhases: EnvelopeShape?) {
            Assertions.assertEquals(expectedPhases.size, envelope.size())
            for (i in expectedPhases.indices) EnvelopeShape.Companion.check(
                envelope.get(i),
                expectedPhases[i],
            )
        }
    }
}
