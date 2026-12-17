package fr.sncf.osrd.envelope_utils

import kotlin.assert
import kotlin.math.min

object DoubleUtils {
    /** Clamp a value between a given range */
    fun clamp(value: Double, min: Double, max: Double): Double {
        assert(min <= max)
        if (value < min) return min
        return min(value, max)
    }

    /** Flips the sign of value if flip is negative */
    fun conditionalNegate(value: Double, flip: Double): Double {
        val rawValue = value.toRawBits()
        val rawFlip = flip.toRawBits()
        // The last bit of a float encodes its sign. take the sign bit from flip and xor it with
        // value.
        val signBit = rawFlip and Long.MIN_VALUE
        return Double.fromBits(rawValue xor signBit)
    }

    /** Compare a and b along a given direction */
    fun dirCompare(direction: Double, a: Double, b: Double): Double {
        return conditionalNegate(a - b, direction)
    }
}
