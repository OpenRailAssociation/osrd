package fr.sncf.osrd.envelope_utils

/** This class can be used to compute average values over distances, adding segments iteratively. */
class DistanceAverage {
    private var totalWeightedValue = 0.0
    private var totalLength = 0.0

    /** Add a segment of size `length`, with an average value of `value` */
    fun addSegment(length: Double, value: Double) {
        totalWeightedValue += value * length
        totalLength += length
    }

    val average: Double
        /** Returns the average value over all the given segments */
        get() = totalWeightedValue / totalLength
}
