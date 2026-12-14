package fr.sncf.osrd.envelope.part.constraints

import fr.sncf.osrd.envelope.EnvelopePoint

interface EnvelopePartConstraint {
    /** Returns whether the first point of an envelope part satisfies a constraint */
    fun initCheck(position: Double, speed: Double, direction: Double): Boolean

    /** Returns whether the constraint sets a minimum value on the simulation speed. */
    val isFloor: Boolean

    /** Returns whether the constraint sets a position limit. */
    fun hasPositionConstraint(): Boolean

    /** Intersects a segment (start excluded, end included) with this constraint */
    fun stepCheck(
        startPos: Double,
        startSpeed: Double,
        endPos: Double,
        endSpeed: Double,
    ): EnvelopePoint?
}

enum class EnvelopePartConstraintType {
    FLOOR,
    CEILING,
    EQUAL,
}
