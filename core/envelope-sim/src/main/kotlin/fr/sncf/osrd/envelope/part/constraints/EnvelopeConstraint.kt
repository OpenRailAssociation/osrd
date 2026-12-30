package fr.sncf.osrd.envelope.part.constraints

import fr.sncf.osrd.envelope.Envelope
import fr.sncf.osrd.envelope.EnvelopeCursor
import fr.sncf.osrd.envelope.EnvelopeCursor.NextStepResult
import fr.sncf.osrd.envelope.EnvelopePhysics.interpolateStepSpeed
import fr.sncf.osrd.envelope.EnvelopePhysics.intersectSteps
import fr.sncf.osrd.envelope.EnvelopePoint
import fr.sncf.osrd.utils.areSpeedsEqual
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

class EnvelopeConstraint(val envelope: Envelope, private val type: EnvelopePartConstraintType) :
    EnvelopePartConstraint {
    private var cursor: EnvelopeCursor? = null

    override fun initCheck(position: Double, speed: Double, direction: Double): Boolean {
        val partIndex = envelope.findRightDir(position, direction)

        // if the position is off the envelope, fail
        if (partIndex < 0) return false

        val part = envelope.get(partIndex)
        val stepIndex = part.findRightDir(position, direction)
        val envelopeSpeed = part.interpolateSpeed(stepIndex, position)
        cursor = EnvelopeCursor(envelope, direction < 0, partIndex, stepIndex, position)
        return when (type) {
            EnvelopePartConstraintType.CEILING ->
                envelopeSpeed > speed || areSpeedsEqual(envelopeSpeed, speed)
            EnvelopePartConstraintType.FLOOR ->
                envelopeSpeed < speed || areSpeedsEqual(envelopeSpeed, speed)
            EnvelopePartConstraintType.EQUAL -> areSpeedsEqual(envelopeSpeed, speed)
        }
    }

    override val isFloor: Boolean
        get() = type != EnvelopePartConstraintType.CEILING

    override fun hasPositionConstraint(): Boolean {
        return true
    }

    // region INTERSECTION
    private enum class NextPointKind {
        /** The base has a point at this position */
        BASE_POINT,

        /** The overlay has a point at this position */
        OVERLAY_POINT,

        /** Both the base and the overlay curves have a point at this position */
        BOTH_POINTS,
    }

    private data class NextPoint(
        var kind: NextPointKind,
        var pointPosition: Double,
        var baseSpeed: Double,
        var overlaySpeed: Double,
    )

    /**
     * Given the next point of the overlay, finds the next point after the cursor, which could
     * either be part of the base curve or the overlay curve
     */
    private fun getNextPoint(
        lastOverlayPos: Double,
        lastOverlaySpeed: Double,
        overlayPos: Double,
        overlaySpeed: Double,
    ): NextPoint {
        // two possible cases:
        //  - either the overlay step ends first, and interpolation needs
        //    to be performed on the base curve side
        //  - the base curve step ends first, and interpolation has to be
        //    performed on the overlay step
        val baseStepEnd = cursor!!.stepEndPos
        val delta = cursor!!.comparePos(overlayPos, baseStepEnd)
        return if (delta == 0.0) {
            NextPoint(
                kind = NextPointKind.BOTH_POINTS,
                pointPosition = overlayPos,
                baseSpeed = cursor!!.stepEndSpeed,
                overlaySpeed = overlaySpeed,
            )
        } else if (delta < 0) {
            // the overlay point comes first, interpolate on the base
            val baseBeginPos = cursor!!.stepBeginPos
            NextPoint(
                kind = NextPointKind.OVERLAY_POINT,
                pointPosition = overlayPos,
                baseSpeed =
                    interpolateStepSpeed(
                        baseBeginPos,
                        cursor!!.stepEndPos,
                        cursor!!.stepBeginSpeed,
                        cursor!!.stepEndSpeed,
                        overlayPos - baseBeginPos,
                    ),
                overlaySpeed = overlaySpeed,
            )
        } else {
            // the base point comes first, interpolate on the overlay
            NextPoint(
                kind = NextPointKind.BASE_POINT,
                pointPosition = baseStepEnd,
                baseSpeed = cursor!!.stepEndSpeed,
                overlaySpeed =
                    interpolateStepSpeed(
                        lastOverlayPos,
                        overlayPos,
                        lastOverlaySpeed,
                        overlaySpeed,
                        baseStepEnd - lastOverlayPos,
                    ),
            )
        }
    }

    /**
     * Intersects the base curve with the overlay curve. It takes the overlay step data, and adds
     * the intersection point if any.
     *
     * @return Whether an intersection occurred
     */
    private fun intersect(
        lastPos: Double,
        lastSpeed: Double,
        position: Double,
        speed: Double,
    ): EnvelopePoint? {
        // if the speed ranges do not even intersect, there is no intersection
        val baseMin = min(cursor!!.stepEndSpeed, cursor!!.stepBeginSpeed)
        val baseMax = max(cursor!!.stepEndSpeed, cursor!!.stepBeginSpeed)
        val overlayMin = min(lastSpeed, speed)
        val overlayMax = max(lastSpeed, speed)
        if (type == EnvelopePartConstraintType.CEILING && overlayMax < baseMin) return null
        if (type == EnvelopePartConstraintType.FLOOR && overlayMin > baseMax) return null

        // look for the next point by position, and interpolate both curves to find the minimum
        val curveEvent = getNextPoint(lastPos, lastSpeed, position, speed)
        val speedDelta = curveEvent.overlaySpeed - curveEvent.baseSpeed
        // if the constraint is a ceiling and the overlay is still the minimum, it's all good
        if (type == EnvelopePartConstraintType.CEILING && speedDelta < 0) return null
        // if the constraint is a floor and the overlay is still the maximum, it's all good
        if (type == EnvelopePartConstraintType.FLOOR && speedDelta > 0) return null

        // if the curves intersect exactly at the next point, use some simplifications
        if (abs(speedDelta) < 1e-8) {
            if (curveEvent.kind != NextPointKind.BASE_POINT) return EnvelopePoint(position, speed)
            return EnvelopePoint(curveEvent.pointPosition, curveEvent.overlaySpeed)
        }

        // otherwise, find the intersection point the hard way
        return intersectSteps(
            lastPos,
            lastSpeed,
            position,
            speed,
            cursor!!.stepBeginPos,
            cursor!!.stepBeginSpeed,
            cursor!!.stepEndPos,
            cursor!!.stepEndSpeed,
        )
    }

    // endregion
    private fun handleNewPart(
        lastOverlayPos: Double,
        lastOverlaySpeed: Double,
        position: Double,
        speed: Double,
    ): EnvelopePoint? {
        val partStart = cursor!!.stepBeginPos
        val partStartSpeed = cursor!!.stepBeginSpeed
        val overlaySpeed =
            interpolateStepSpeed(
                lastOverlayPos,
                position,
                lastOverlaySpeed,
                speed,
                partStart - lastOverlayPos,
            )

        if (type == EnvelopePartConstraintType.CEILING && partStartSpeed > overlaySpeed) return null
        if (type == EnvelopePartConstraintType.FLOOR && partStartSpeed < overlaySpeed) return null

        return EnvelopePoint(partStart, overlaySpeed)
    }

    override fun stepCheck(
        startPos: Double,
        startSpeed: Double,
        endPos: Double,
        endSpeed: Double,
    ): EnvelopePoint? {
        while (cursor!!.comparePos(endPos, cursor!!.stepBeginPos) > 0) {
            // attempt to find an intersection
            var inter = intersect(startPos, startSpeed, endPos, endSpeed)
            if (inter != null) return inter

            val stepEndPos = cursor!!.stepEndPos
            if (cursor!!.comparePos(endPos, stepEndPos) < 0) break

            val stepRes = cursor!!.nextStep()

            // if stepping resulted in switching to a new base part, check if the first point of the
            // envelope part starts over the overlay
            if (stepRes == NextStepResult.NEXT_PART) {
                inter = handleNewPart(startPos, startSpeed, endPos, endSpeed)
                if (inter != null) return inter
            }

            // if the overlay steps ends after the curve, cut it
            if (stepRes == NextStepResult.NEXT_REACHED_END) {
                val interSpeed =
                    interpolateStepSpeed(
                        startPos,
                        endPos,
                        startSpeed,
                        endSpeed,
                        stepEndPos - startPos,
                    )
                return EnvelopePoint(stepEndPos, interSpeed)
            }
        }

        // no intersection with the base curve was found
        return null
    }
}
