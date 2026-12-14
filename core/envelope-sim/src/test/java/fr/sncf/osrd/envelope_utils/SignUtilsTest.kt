package fr.sncf.osrd.envelope_utils

import fr.sncf.osrd.envelope_utils.DoubleUtils.conditionalNegate
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class SignUtilsTest {
    fun checkCondNegate(value: Double) {
        Assertions.assertEquals(value, conditionalNegate(value, 1.0))
        Assertions.assertEquals(-value, conditionalNegate(value, -1.0))
    }

    @Test
    fun flipRegular() {
        checkCondNegate(0.0)
        checkCondNegate(-0.0)
        checkCondNegate(2.0)
        checkCondNegate(-2.0)
        checkCondNegate(1.0)
        checkCondNegate(-1.0)
        checkCondNegate(10000.0)
        checkCondNegate(-10000.0)
        checkCondNegate(Double.MAX_VALUE)
        checkCondNegate(Double.MIN_VALUE)
        checkCondNegate(Double.POSITIVE_INFINITY)
        checkCondNegate(Double.NEGATIVE_INFINITY)
    }
}
