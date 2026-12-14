package fr.sncf.osrd.envelope.part

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope.EnvelopePhysics.interpolateStepTime
import fr.sncf.osrd.envelope.EnvelopePoint
import fr.sncf.osrd.envelope.part.constraints.EnvelopePartConstraint
import fr.sncf.osrd.envelope_utils.DoubleUtils
import fr.sncf.osrd.utils.SelfTypeHolder
import fr.sncf.osrd.utils.areSpeedsEqual

class ConstrainedEnvelopePartBuilder(
    val sink: EnvelopePartConsumer,
    vararg var constraints: EnvelopePartConstraint,
) : InteractiveEnvelopePartConsumer {
    var lastIntersection: Int = -1
    override var lastPos: Double = Double.NaN
    override var lastSpeed: Double = Double.NaN
    private var direction: Double = Double.NaN

    fun hadIntersection(): Boolean {
        return lastIntersection != -1
    }

    private fun intersect(position: Double, speed: Double): EnvelopePoint? {
        // check if this step intersects with any constraint
        var nextInter: EnvelopePoint? = null
        var nextInterConstraint = -1
        for (i in constraints.indices) {
            val constraint = constraints[i]
            // if this constraint does not intersect, skip it
            val curInter = constraint.stepCheck(lastPos, lastSpeed, position, speed) ?: continue
            // if this is the first intersection, or it is closer than the previous one, keep it
            if (
                nextInter != null &&
                    DoubleUtils.dirCompare(
                        direction,
                        curInter.position,
                        nextInter.position,
                    ) >= 0
            )
                continue
            nextInter = curInter
            nextInterConstraint = i
        }
        lastIntersection = nextInterConstraint
        return nextInter
    }

    override fun initEnvelopePart(position: Double, speed: Double, direction: Double): Boolean {
        for (constraint in constraints) if (!constraint.initCheck(position, speed, direction))
            return false
        this.lastPos = position
        this.lastSpeed = speed
        this.direction = direction
        sink.initEnvelopePart(position, speed, direction)
        return true
    }

    override fun addStep(position: Double, speed: Double): Boolean {
        var position = position
        var speed = speed
        assert(!hadIntersection())

        // try to find an intersection with some constraint
        val intersection = intersect(position, speed)

        // if an intersection was found, cut the step
        if (intersection != null) {
            position = intersection.position
            speed = intersection.speed
        }

        lastPos = position
        lastSpeed = speed
        sink.addStep(position, speed)
        return intersection == null
    }

    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    override fun addStep(position: Double, speed: Double, timeDelta: Double): Boolean {
        var position = position
        var speed = speed
        var timeDelta = timeDelta
        assert(!hadIntersection())

        // try to find an intersection with some constraint
        val intersection = intersect(position, speed)

        // if an intersection was found, cut the step
        if (intersection != null) {
            position = intersection.position
            speed = intersection.speed
            if (position == lastPos) {
                assert(areSpeedsEqual(speed, lastSpeed))
                speed = lastSpeed
                timeDelta = 0.0
            } else timeDelta = interpolateStepTime(lastPos, position, lastSpeed, speed)
        }

        lastPos = position
        lastSpeed = speed
        sink.addStep(position, speed, timeDelta)
        return intersection == null
    }

    override fun <T : SelfTypeHolder> setAttr(attr: T) {
        sink.setAttr(attr)
    }

    override fun setAttrs(attrs: Iterable<SelfTypeHolder>) {
        sink.setAttrs(attrs)
    }

    override fun checkConstraints() {
        assert(
            constraints.any { it.isFloor },
        ) {
            "Simulation without speed floor can cause infinite loops at speed=0"
        }
        assert(
            constraints.any { it.hasPositionConstraint() },
        ) {
            "Simulations without position constraints can cause infinite loops"
        }
    }
}
