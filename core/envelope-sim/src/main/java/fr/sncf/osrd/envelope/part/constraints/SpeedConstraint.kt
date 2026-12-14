package fr.sncf.osrd.envelope.part.constraints

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope.EnvelopePhysics.intersectStepWithSpeed
import fr.sncf.osrd.envelope.EnvelopePoint

@SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
class SpeedConstraint(val speedConstraint: Double, private val type: EnvelopePartConstraintType) :
    EnvelopePartConstraint {
    override fun initCheck(position: Double, speed: Double, direction: Double): Boolean {
        return when (type) {
            EnvelopePartConstraintType.CEILING -> speed <= speedConstraint
            EnvelopePartConstraintType.FLOOR -> speed >= speedConstraint
            EnvelopePartConstraintType.EQUAL -> speed == speedConstraint
        }
    }

    override val isFloor: Boolean
        get() = type != EnvelopePartConstraintType.CEILING

    override fun hasPositionConstraint(): Boolean {
        return false
    }

    override fun stepCheck(
        startPos: Double,
        startSpeed: Double,
        endPos: Double,
        endSpeed: Double,
    ): EnvelopePoint? {
        when (type) {
            EnvelopePartConstraintType.CEILING -> if (endSpeed < speedConstraint) return null
            EnvelopePartConstraintType.FLOOR -> if (endSpeed > speedConstraint) return null
            EnvelopePartConstraintType.EQUAL -> if (endSpeed == speedConstraint) return null
        }
        val interPosition =
            intersectStepWithSpeed(startPos, startSpeed, endPos, endSpeed, speedConstraint)
        return EnvelopePoint(interPosition, speedConstraint)
    }
}
