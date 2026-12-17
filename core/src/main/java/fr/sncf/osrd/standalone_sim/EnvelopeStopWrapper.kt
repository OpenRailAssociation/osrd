package fr.sncf.osrd.standalone_sim

import fr.sncf.osrd.envelope.Envelope
import fr.sncf.osrd.envelope.EnvelopeInterpolate
import fr.sncf.osrd.envelope.EnvelopeTimeInterpolate
import fr.sncf.osrd.envelope_utils.DoubleUtils
import fr.sncf.osrd.train.TrainStop
import fr.sncf.osrd.utils.arePositionsEqual

/**
 * Wraps an envelope with stops, to include the stop durations when getting the time at any point.
 * When getting the time at an exact stop location, the stop *is included*.
 */
class EnvelopeStopWrapper(val envelope: EnvelopeInterpolate, val stops: List<TrainStop>) :
    EnvelopeInterpolate {
    private fun interpolate(position: Double, isArrivalAt: Boolean): Double {
        var stopTime = 0.0
        for (stop in stops) {
            if (arePositionsEqual(stop.position, position)) {
                if (isArrivalAt) break
            } else if (position < stop.position) break
            stopTime += stop.duration
        }
        return (stopTime +
            (if (isArrivalAt) envelope.interpolateArrivalAt(position)
            else
                envelope.interpolateDepartureFrom(
                    position,
                )))
    }

    override fun interpolateArrivalAt(position: Double): Double {
        return interpolate(position, true)
    }

    override fun interpolateDepartureFrom(position: Double): Double {
        return interpolate(position, false)
    }

    override fun interpolateArrivalAtUS(position: Double): Long {
        return (this.interpolateArrivalAt(position) * 1000000).toLong()
    }

    override fun interpolateDepartureFromUS(position: Double): Long {
        return (this.interpolateDepartureFrom(position) * 1000000).toLong()
    }

    override fun interpolateArrivalAtClamp(position: Double): Double {
        return interpolateArrivalAt(DoubleUtils.clamp(position, 0.0, envelope.endPos))
    }

    override fun interpolateDepartureFromClamp(position: Double): Double {
        return interpolateDepartureFrom(DoubleUtils.clamp(position, 0.0, envelope.endPos))
    }

    override val beginPos: Double
        get() = envelope.beginPos

    override val endPos: Double
        get() = envelope.endPos

    override val totalTime: Double
        get() =
            (envelope.totalTime +
                stops.stream().mapToDouble { stop: TrainStop? -> stop!!.duration }.sum())

    override val rawEnvelopeIfSingle: Envelope?
        get() = envelope.rawEnvelopeIfSingle

    /** Returns all the points as (time, speed, position), with time adjusted for stop duration */
    override fun iteratePoints(): List<EnvelopeTimeInterpolate.EnvelopePoint> {
        val res = mutableListOf<EnvelopeTimeInterpolate.EnvelopePoint>()
        var sumPreviousStopDuration = 0.0
        var stopIndex = 0
        for (point in envelope.iteratePoints()) {
            val shiftedTime = point.time + sumPreviousStopDuration
            val shiftedPoint =
                EnvelopeTimeInterpolate.EnvelopePoint(shiftedTime, point.speed, point.position)
            res.add(shiftedPoint)
            if (stopIndex < stops.size && point.position >= stops[stopIndex].position) {
                val stopDuration = stops[stopIndex].duration
                res.add(
                    EnvelopeTimeInterpolate.EnvelopePoint(
                        shiftedTime + stopDuration,
                        point.speed,
                        stops[stopIndex].position,
                    ),
                )
                stopIndex++
                sumPreviousStopDuration += stopDuration
            }
        }
        return res
    }

    override fun maxSpeedInRange(beginPos: Double, endPos: Double): Double {
        return envelope.maxSpeedInRange(beginPos, endPos)
    }
}
