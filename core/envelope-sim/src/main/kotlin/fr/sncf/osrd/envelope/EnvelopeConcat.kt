package fr.sncf.osrd.envelope

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope_utils.DoubleUtils
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * This class is used to concatenate envelopes without a deep copy of all the underlying data. All
 * envelopes are expected to start at position 0.
 */
class EnvelopeConcat
private constructor(
    private val envelopes: List<LocatedEnvelopeInterpolate>,
    override val endPos: Double,
) : EnvelopeInterpolate {
    override fun interpolateArrivalAt(position: Double): Double {
        val envelope =
            checkNotNull(findEnvelopeLeftAt(position)) {
                "Trying to interpolate time outside of the envelope"
            }
        return envelope.startTime +
            envelope.envelope.interpolateArrivalAtClamp(position - envelope.startOffset)
    }

    override fun interpolateDepartureFrom(position: Double): Double {
        val envelope =
            checkNotNull(findEnvelopeRightAt(position)) {
                "Trying to interpolate time outside of the envelope"
            }
        return envelope.startTime +
            envelope.envelope.interpolateDepartureFromClamp(position - envelope.startOffset)
    }

    override fun interpolateArrivalAtUS(position: Double): Long {
        return (interpolateArrivalAt(position) * 1000000).toLong()
    }

    override fun interpolateDepartureFromUS(position: Double): Long {
        return (interpolateDepartureFrom(position) * 1000000).toLong()
    }

    override fun interpolateArrivalAtClamp(position: Double): Double {
        return interpolateArrivalAt(DoubleUtils.clamp(position, 0.0, endPos))
    }

    override fun interpolateDepartureFromClamp(position: Double): Double {
        return interpolateDepartureFrom(DoubleUtils.clamp(position, 0.0, endPos))
    }

    override val beginPos: Double
        get() = 0.0

    override val totalTime: Double
        get() = envelopes.last().let { it.startTime + it.envelope.totalTime }

    override val rawEnvelopeIfSingle: Envelope?
        get() = null

    override fun iteratePoints(): List<EnvelopeTimeInterpolate.EnvelopePoint> {
        return envelopes.flatMap {
            it.envelope.iteratePoints().map { point ->
                EnvelopeTimeInterpolate.EnvelopePoint(
                    point.time + it.startTime,
                    point.speed,
                    point.position + it.startOffset,
                )
            }
        }
    }

    /** Returns the envelope at the given position. */
    private fun findEnvelopeLeftAt(position: Double): LocatedEnvelopeInterpolate? {
        val index = findEnvelopeIndexAt(position, true)
        return if (index == -1) null else envelopes[index]
    }

    /** Returns the envelope at the given position. */
    private fun findEnvelopeRightAt(position: Double): LocatedEnvelopeInterpolate? {
        val index = findEnvelopeIndexAt(position, false)
        return if (index == -1) null else envelopes[index]
    }

    /** Returns the index of the envelope at the given position. */
    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    private fun findEnvelopeIndexAt(position: Double, searchLeft: Boolean): Int {
        if (position < 0) return -1
        var lowerBound = 0 // included
        var upperBound = envelopes.size // excluded
        while (lowerBound < upperBound) {
            val i = (lowerBound + upperBound) / 2
            val envelope = envelopes[i]
            if (position < envelope.startOffset) {
                upperBound = i
            } else if (position > envelope.startOffset + envelope.envelope.endPos) {
                lowerBound = i + 1
            } else if (searchLeft && position == envelope.startOffset && i > 0) {
                return i - 1
            } else if (
                !searchLeft &&
                    position == envelope.startOffset + envelope.envelope.endPos &&
                    i < envelopes.size - 1
            ) {
                return i + 1
            } else {
                return i
            }
        }
        return -1
    }

    override fun maxSpeedInRange(beginPos: Double, endPos: Double): Double {
        val firstEnvelopeIndex = findEnvelopeIndexAt(beginPos, false)
        assert(firstEnvelopeIndex != -1) { "Trying to interpolate time outside of the envelope" }
        val firstEnvelope = envelopes[firstEnvelopeIndex]
        val firstEnvelopeMaxSpeed =
            firstEnvelope.envelope.maxSpeedInRange(
                beginPos - firstEnvelope.startOffset,
                min(firstEnvelope.envelope.endPos, endPos - firstEnvelope.startOffset),
            )

        val lastEnvelopeIndex = findEnvelopeIndexAt(endPos, true)
        if (lastEnvelopeIndex == firstEnvelopeIndex) return firstEnvelopeMaxSpeed
        assert(lastEnvelopeIndex != -1) { "Trying to interpolate time outside of the envelope" }
        val lastEnvelope = envelopes[lastEnvelopeIndex]
        var endOffset = endPos - lastEnvelope.startOffset
        if (abs(endOffset - lastEnvelope.envelope.endPos) < 1e-6) {
            endOffset = lastEnvelope.envelope.endPos
        }
        val lastEnvelopeMaxSpeed = lastEnvelope.envelope.maxSpeedInRange(0.0, endOffset)

        var maxSpeed = max(firstEnvelopeMaxSpeed, lastEnvelopeMaxSpeed)
        for (i in firstEnvelopeIndex + 1..<lastEnvelopeIndex) {
            val envelope = envelopes[i]
            val speed = envelope.envelope.maxSpeedInRange(0.0, envelope.envelope.endPos)
            if (speed > maxSpeed) maxSpeed = speed
        }

        return maxSpeed
    }

    data class LocatedEnvelopeInterpolate(
        val envelope: EnvelopeInterpolate,
        val startOffset: Double,
        val startTime: Double,
    )

    companion object {
        /** Creates an instance from a list of envelopes */
        fun from(envelopes: List<EnvelopeInterpolate>): EnvelopeConcat {
            val locatedEnvelopes = initLocatedEnvelopes(envelopes)
            val lastEnvelope = locatedEnvelopes[locatedEnvelopes.size - 1]
            val endPos = lastEnvelope.startOffset + lastEnvelope.envelope.endPos
            return EnvelopeConcat(locatedEnvelopes, endPos)
        }

        /**
         * Creates an instance from a list of located envelopes. Avoids redundant initialization
         * when elements are appended to one envelope list.
         */
        fun fromLocated(envelopes: List<LocatedEnvelopeInterpolate>): EnvelopeConcat {
            val lastEnvelope = envelopes[envelopes.size - 1]
            val endPos = lastEnvelope.startOffset + lastEnvelope.envelope.endPos
            return EnvelopeConcat(envelopes, endPos)
        }

        /** Place all envelopes in a record containing the offset on which they start */
        private fun initLocatedEnvelopes(
            envelopes: List<EnvelopeInterpolate>,
        ): List<LocatedEnvelopeInterpolate> {
            var currentOffset = 0.0
            var currentTime = 0.0
            val res = ArrayList<LocatedEnvelopeInterpolate>()
            for (envelope in envelopes) {
                res.add(LocatedEnvelopeInterpolate(envelope, currentOffset, currentTime))
                currentOffset += envelope.endPos
                currentTime += envelope.totalTime
            }
            return res
        }
    }
}
