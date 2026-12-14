package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.OverlayEnvelopeBuilder.Companion.forward
import fr.sncf.osrd.envelope.part.EnvelopePartBuilder
import fr.sncf.osrd.envelope_sim.EnvelopeProfile
import fr.sncf.osrd.envelope_utils.CmpOperator
import fr.sncf.osrd.utils.SelfTypeHolder
import kotlin.math.abs

object EnvelopeSpeedCap {
    /** Adds a global speed limit to an envelope */
    fun from(base: Envelope, attrs: Collection<SelfTypeHolder>, speedLimit: Double): Envelope {
        val cursor = EnvelopeCursor(base, false)
        val builder = forward(base)
        val newAttrs = HashSet(attrs)
        newAttrs.add(EnvelopeProfile.CONSTANT_SPEED)
        while (cursor.findSpeed(speedLimit, CmpOperator.STRICTLY_HIGHER)) {
            val startPos = cursor.getPosition()

            val partBuilder = EnvelopePartBuilder()
            partBuilder.setAttrs(newAttrs)
            partBuilder.initEnvelopePart(startPos, speedLimit, 1.0)

            val hasNotReachedEnd = cursor.findSpeed(speedLimit, CmpOperator.STRICTLY_LOWER)
            assert(hasNotReachedEnd != cursor.hasReachedEnd())
            val endPosition = if (hasNotReachedEnd) cursor.getPosition() else cursor.envelopeEndPos

            val plateauLength = abs(endPosition - startPos)
            val plateauDuration = plateauLength / speedLimit
            partBuilder.addStep(endPosition, speedLimit, plateauDuration)
            cursor.findPosition(endPosition)
            builder.addPart(partBuilder.build())
        }
        val res = builder.build()
        assert(!base.continuous || res.continuous)
        return res
    }
}
