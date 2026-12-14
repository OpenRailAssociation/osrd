package fr.sncf.osrd.envelope_utils

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import kotlin.math.sign

enum class CmpOperator(val isStrict: Boolean, val expectedSign: Double) {
    STRICTLY_LOWER(true, -1.0),
    LOWER(false, -1.0),
    STRICTLY_HIGHER(true, 1.0),
    HIGHER(false, 1.0);

    companion object {
        /** Compares value with reference */
        @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
        fun compare(valueA: Double, operator: CmpOperator, valueB: Double): Boolean {
            val resSign = sign(valueA - valueB)
            if (resSign == 0.0) return !operator.isStrict
            return resSign == operator.expectedSign
        }
    }
}
