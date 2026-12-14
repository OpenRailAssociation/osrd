package fr.sncf.osrd.envelope.part.constraints

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope.EnvelopePhysics.interpolateStepSpeed
import fr.sncf.osrd.envelope.EnvelopePoint

class PositionConstraint(val rangeBegin: Double, val rangeEnd: Double) : EnvelopePartConstraint {
    override fun initCheck(position: Double, speed: Double, direction: Double): Boolean {
        return position in rangeBegin..rangeEnd
    }

    override val isFloor: Boolean
        get() = false

    override fun hasPositionConstraint(): Boolean {
        return true
    }

    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    override fun stepCheck(
        startPos: Double,
        startSpeed: Double,
        endPos: Double,
        endSpeed: Double,
    ): EnvelopePoint? {
        if (endPos > rangeBegin && endPos < rangeEnd) return null
        if (endPos == rangeBegin || endPos == rangeEnd) return EnvelopePoint(endPos, endSpeed)

        val interPos = if (endPos < rangeBegin) rangeBegin else rangeEnd
        val offset = interPos - startPos
        val speed = interpolateStepSpeed(startPos, endPos, startSpeed, endSpeed, offset)
        return EnvelopePoint(interPos, speed)
    }
}
