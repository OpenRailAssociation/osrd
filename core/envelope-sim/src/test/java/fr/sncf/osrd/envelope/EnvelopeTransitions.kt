package fr.sncf.osrd.envelope

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import org.junit.jupiter.api.Assertions

object EnvelopeTransitions {
    /** Validates the position and space continuity of envelope part transitions */
    fun checkPositions(envelope: Envelope, delta: Double, vararg expectedTransitions: Double) {
        assert(expectedTransitions.size == envelope.size() - 1) {
            "Expected number of transitions does not match"
        }
        for (i in 0..<envelope.size() - 1) {
            val curPart = envelope.get(i)
            val nextPart = envelope.get(i + 1)
            Assertions.assertEquals(curPart.endPos, nextPart.beginPos)
            Assertions.assertEquals(expectedTransitions[i], curPart.endPos, delta)
        }
    }

    /** Validates the speed continuity of envelope part transitions */
    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    fun checkContinuity(envelope: Envelope, vararg expectedContinuity: Boolean) {
        for (i in 0..<envelope.size() - 1) {
            val curPart = envelope.get(i)
            val nextPart = envelope.get(i + 1)
            val isContinuous = curPart.endSpeed == nextPart.beginSpeed
            Assertions.assertEquals(expectedContinuity[i], isContinuous)
        }
    }
}
