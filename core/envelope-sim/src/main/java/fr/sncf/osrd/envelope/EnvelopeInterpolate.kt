package fr.sncf.osrd.envelope

interface EnvelopeInterpolate : EnvelopeTimeInterpolate, EnvelopeSpeedInterpolate

interface EnvelopeSpeedInterpolate {
    fun maxSpeedInRange(beginPos: Double, endPos: Double): Double
}
