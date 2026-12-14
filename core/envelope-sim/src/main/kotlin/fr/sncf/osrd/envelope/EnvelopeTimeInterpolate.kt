package fr.sncf.osrd.envelope

interface EnvelopeTimeInterpolate {
    /** Computes the time required to get to a given point of the envelope */
    fun interpolateArrivalAt(position: Double): Double

    /**
     * Computes last time when the train is at a given point of the envelope (including stop
     * duration if at stop)
     */
    fun interpolateDepartureFrom(position: Double): Double

    /** Computes the time required to get to a given point of the envelope in microseconds */
    fun interpolateArrivalAtUS(position: Double): Long

    /**
     * Computes last time when the train is at a given point of the envelope (including stop
     * duration if at stop) in microseconds
     */
    fun interpolateDepartureFromUS(position: Double): Long

    /**
     * Computes the time required to get to a given point of the envelope, clamping the position to
     * [0, envelope length] first
     */
    fun interpolateArrivalAtClamp(position: Double): Double

    /**
     * Computes last time when the train is at a given point of the envelope (including stop
     * duration if at stop), clamping the position to [0, envelope length] first
     */
    fun interpolateDepartureFromClamp(position: Double): Double

    /** Returns the start position of the envelope */
    val beginPos: Double

    /** Returns the end position of the envelope */
    val endPos: Double

    /** Returns the total time of the envelope */
    val totalTime: Double

    /**
     * Get underlying envelope if it's not a concatenation (null in that case) Note: Building the
     * single envelope from the concatenation does not look good performance-wise Probably better to
     * just ask the required capacity from the interface in that case. Ex: List<EnvelopePoint>
     * getIntersections(envelope: EnvelopeInterpolate) </EnvelopePoint>
     */
    val rawEnvelopeIfSingle: Envelope?

    data class EnvelopePoint(val time: Double, val speed: Double, val position: Double)

    fun iteratePoints(): List<EnvelopePoint>
}
