package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.EnvelopePhysics.intersectStepWithSpeed
import fr.sncf.osrd.envelope.part.EnvelopePart
import fr.sncf.osrd.envelope_utils.CmpOperator
import java.util.function.Predicate
import kotlin.math.abs

class EnvelopeCursor {
    /** The number of times this cursor was moved */
    var revision: Int
        private set

    enum class NextStepResult {
        NEXT_STEP,
        NEXT_PART,
        NEXT_REACHED_END,
    }

    /** The envelope the cursor iterates over */
    val envelope: Envelope

    /** Whether the builder works in reverse */
    val reverse: Boolean

    /** Should always be envelope.get(partIndex) */
    var part: EnvelopePart
        private set
        get() {
            assert(!hasReachedEnd())
            return field
        }

    /** The index of part inside the base envelope, or -1 if the end was reached */
    private var partIndex: Int

    /** The current index inside part, or -1 if the end was reached */
    private var stepIndex: Int

    /** The position in the envelope, or NaN if the end was reached */
    private var position: Double

    /** The speed at the current position, or NaN if it should be interpolated */
    private var speed: Double

    fun hasReachedEnd(): Boolean {
        return partIndex == -1
    }

    /** Creates a new envelope cursor */
    constructor(
        envelope: Envelope,
        reverse: Boolean,
        partIndex: Int,
        stepIndex: Int,
        position: Double,
    ) {
        this.envelope = envelope
        this.reverse = reverse
        this.partIndex = partIndex
        this.part = envelope.get(this.partIndex)
        this.stepIndex = stepIndex
        this.position = position
        this.speed = Double.NaN
        this.revision = 0
    }

    /** Creates a new envelope cursor */
    constructor(envelope: Envelope, reverse: Boolean) {
        this.envelope = envelope
        this.reverse = reverse
        this.partIndex = firstIndex(this.envelope.size())
        this.part = envelope.get(this.partIndex)
        this.stepIndex = firstIndex(this.part.stepCount())
        this.position = this.stepBeginPos
        this.speed = Double.NaN
        this.revision = 0
    }

    fun getStepIndex(): Int {
        assert(!hasReachedEnd())
        return stepIndex
    }

    fun getPartIndex(): Int {
        assert(!hasReachedEnd())
        return partIndex
    }

    fun getPosition(): Double {
        assert(!hasReachedEnd())
        return position
    }

    private fun firstIndex(size: Int): Int {
        if (reverse) return size - 1
        return 0
    }

    private fun lastIndex(size: Int): Int {
        if (reverse) return 0
        return size - 1
    }

    /** Returns the next index, or -1 if there is no valid next index */
    private fun nextIndex(cur: Int, size: Int): Int {
        if (reverse) {
            val res = cur - 1
            if (res < 0) return -1
            return res
        } else {
            val res = cur + 1
            if (res >= size) return -1
            return res
        }
    }

    private fun getStepBeginPos(part: EnvelopePart, stepIndex: Int): Double {
        if (reverse) return part.getEndPos(stepIndex)
        return part.getBeginPos(stepIndex)
    }

    val stepBeginPos: Double
        get() = getStepBeginPos(part, stepIndex)

    private fun getStepEndPos(part: EnvelopePart, stepIndex: Int): Double {
        if (reverse) return part.getBeginPos(stepIndex)
        return part.getEndPos(stepIndex)
    }

    val stepEndPos: Double
        get() = getStepEndPos(part, stepIndex)

    fun getStepLength(): Double {
        return stepEndPos - stepBeginPos
    }

    val stepBeginSpeed: Double
        get() = getStepBeginSpeed(part, stepIndex)

    private fun getStepBeginSpeed(part: EnvelopePart, stepIndex: Int): Double {
        if (reverse) return part.getEndSpeed(stepIndex)
        return part.getBeginSpeed(stepIndex)
    }

    val stepEndSpeed: Double
        get() = getStepEndSpeed(part, stepIndex)

    private fun getStepEndSpeed(part: EnvelopePart, stepIndex: Int): Double {
        if (reverse) return part.getBeginSpeed(stepIndex)
        return part.getEndSpeed(stepIndex)
    }

    private val partBeginPos: Double
        get() = getStepBeginPos(part, firstIndex(part.stepCount()))

    private val partEndPos: Double
        get() = getStepEndPos(part, lastIndex(part.stepCount()))

    val envelopeEndPos: Double
        /** Returns the end position of the envelope */
        get() {
            if (reverse) return envelope.beginPos
            return envelope.endPos
        }

    /** Compares positions in a direction away manner. */
    fun comparePos(a: Double, b: Double): Double {
        if (reverse) return b - a
        return a - b
    }

    /** Moves the cursor to the end of the envelope */
    fun moveToEnd() {
        partIndex = -1
        stepIndex = -1
        setPosition(Double.NaN)
    }

    fun nextPartIndex(): Int {
        return nextIndex(partIndex, envelope.size())
    }

    /** Moves the cursor to the next part */
    fun nextPart(): Boolean {
        if (hasReachedEnd()) return false

        partIndex = nextPartIndex()
        if (partIndex == -1) {
            moveToEnd()
            return false
        }
        part = envelope.get(partIndex)
        stepIndex = firstIndex(part.stepCount())
        setPosition(this.stepBeginPos)
        return true
    }

    /** Moves the cursor to the beginning of the next step */
    fun nextStep(): NextStepResult {
        if (hasReachedEnd()) return NextStepResult.NEXT_REACHED_END

        assert(partIndex != -1)
        assert(stepIndex != -1)
        stepIndex = nextIndex(stepIndex, part.stepCount())
        if (stepIndex == -1)
            return if (nextPart()) NextStepResult.NEXT_PART else NextStepResult.NEXT_REACHED_END
        setPosition(this.stepBeginPos)
        return NextStepResult.NEXT_STEP
    }

    /** Returns the speed at the location of the cursor */
    fun getSpeed(): Double {
        if (!java.lang.Double.isNaN(speed)) return speed
        return part.interpolateSpeed(stepIndex, position)
    }

    /**
     * Moves the cursor to this position, by looking for the envelope part and step which contain
     * this position
     *
     * @return whether a step with this position was found
     */
    fun findPosition(newPosition: Double): Boolean {
        if (hasReachedEnd()) return false

        assert(comparePos(newPosition, this.position) >= 0) {
            "the new position can only move the cursor forward"
        }

        // find the EnvelopePart which contains the new position
        while (comparePos(this.partEndPos, newPosition) < 0) if (!nextPart()) return false

        // make sure the new position is within the bounds of the found part
        assert(comparePos(this.partBeginPos, newPosition) <= 0)

        // now that we found the envelope part, find the exact step
        while (
            comparePos(
                this.stepEndPos,
                newPosition,
            ) < 0
        ) if (nextStep() == NextStepResult.NEXT_REACHED_END) return false

        // ensure the new position is in the step
        assert(comparePos(this.stepBeginPos, newPosition) <= 0)
        assert(comparePos(newPosition, this.stepEndPos) <= 0)

        setPosition(newPosition)
        return true
    }

    /** Set the position / speed and bumps the revision */
    private fun setPosition(newPosition: Double, newSpeed: Double) {
        // when setting newPosition is the same as current and the speed is force-set, avoid
        // overriding the forced value
        if (
            newPosition == this.position &&
                !java.lang.Double.isNaN(speed) &&
                java.lang.Double.isNaN(newSpeed)
        )
            return

        assert(!java.lang.Double.isInfinite(newPosition))
        assert(java.lang.Double.isNaN(newPosition) || comparePos(position, newPosition) <= 0)
        assert(
            java.lang.Double.isNaN(newSpeed) ||
                abs(
                    newSpeed -
                        part.interpolateSpeed(
                            stepIndex,
                            newPosition,
                        ),
                ) < 0.001,
        )
        position = newPosition
        speed = newSpeed
        revision++
    }

    /** Set the position and bumps the revision */
    private fun setPosition(newPosition: Double) {
        setPosition(newPosition, Double.NaN)
    }

    /** Attempts to find a transition between envelope parts which matches a predicate */
    fun findPartTransition(predicate: TransitionPredicate): Boolean {
        do {
            if (checkPartTransition(predicate)) return true
        } while (nextPart())
        return false
    }

    /** Attempts to find a part which matches a predicate */
    fun findPart(predicate: Predicate<EnvelopePart>): Boolean {
        if (hasReachedEnd()) return false
        do {
            if (predicate.test(part)) return true
        } while (nextPart())
        return false
    }

    /** Find the next point with a speed satisfying a given condition */
    fun findSpeed(speed: Double, operator: CmpOperator): Boolean {
        if (hasReachedEnd()) return false

        // this predicate only matches envelope part which contain a speed which matches
        // the search requirement
        val partPredicate = Predicate { part: EnvelopePart ->
            CmpOperator.compare(
                getPartBound(part, operator),
                operator,
                speed,
            )
        }

        // look for the next envelope part which contains a speed which matches the
        // search requirement. The current envelope part may contain such a point,
        // but it may be **before the cursor**.
        if (!findPart(partPredicate)) return false

        // scan until a step matching the requirement is found
        while (
            !CmpOperator.compare(getSpeed(), operator, speed) &&
                !CmpOperator.compare(this.stepEndSpeed, operator, speed)
        ) {
            val nextStepRes = nextStep()
            if (nextStepRes == NextStepResult.NEXT_REACHED_END) return false
            // if the current part was scanned and contains no matching step,
            // scan for another matching envelope part.
            if (nextStepRes == NextStepResult.NEXT_PART) {
                if (!findPart(partPredicate)) return false
            }
        }

        // if the start of the step satisfies the condition already, there's a discontinuity
        // return immediately, as the cursor is already at the start of the step.
        if (CmpOperator.compare(getSpeed(), operator, speed)) return true

        // otherwise, find the intersecting position inside the step
        val intersectionPos =
            intersectStepWithSpeed(
                this.stepBeginPos,
                this.stepBeginSpeed,
                this.stepEndPos,
                this.stepEndSpeed,
                speed,
            )
        setPosition(intersectionPos, speed)
        return true
    }

    /** Check if the next transition between envelope parts matches the given predicate */
    fun checkPartTransition(predicate: TransitionPredicate): Boolean {
        if (hasReachedEnd()) return false

        // find the next part
        val nextPartInd = nextPartIndex()
        if (nextPartInd == -1) return false
        val nextPart = envelope.get(nextPartInd)

        val curEndIndex = lastIndex(part.stepCount())
        val nextStartIndex = firstIndex(nextPart.stepCount())

        // get the coordinates of the last point of this envelope and the first point of the next
        // envelope
        val curPos = getStepEndPos(part, curEndIndex)
        val curSpeed = getStepEndSpeed(part, curEndIndex)
        val nextPos = getStepBeginPos(nextPart, nextStartIndex)
        val nextSpeed = getStepBeginSpeed(nextPart, nextStartIndex)

        // move the cursor to the end of the current part
        this.stepIndex = curEndIndex
        setPosition(curPos)

        return predicate(curPos, curSpeed, nextPos, nextSpeed)
    }

    /** Check if the current part matches the given predicate */
    fun checkPart(predicate: Predicate<EnvelopePart>): Boolean {
        if (getPosition() < this.partEndPos) return predicate.test(part)
        return false
    }

    /** A predicate which applies to a transition between two points */
    typealias TransitionPredicate =
        (prevPos: Double, prevSpeed: Double, nextPos: Double, nextSpeed: Double) -> Boolean

    companion object {
        fun forward(envelope: Envelope): EnvelopeCursor = EnvelopeCursor(envelope, false)

        fun backward(envelope: Envelope): EnvelopeCursor = EnvelopeCursor(envelope, true)

        private fun getPartBound(part: EnvelopePart, operation: CmpOperator?): Double {
            if (operation == CmpOperator.STRICTLY_HIGHER) return part.maxSpeed
            return part.minSpeed
        }
    }
}
