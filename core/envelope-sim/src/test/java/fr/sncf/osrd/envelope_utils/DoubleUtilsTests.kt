package fr.sncf.osrd.envelope_utils

import fr.sncf.osrd.envelope_utils.DoubleUtils.clamp
import fr.sncf.osrd.envelope_utils.DoubleUtils.conditionalNegate
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class DoubleUtilsTests {
    @Test
    fun testClamp() {
        val a = 5.0
        val clamped = clamp(a, 0.0, 10.0)
        assertEquals(5.0, clamped)
        val bottomClamped = clamp(a, 7.0, 10.0)
        assertEquals(7.0, bottomClamped)
        val topClamped = clamp(a, 0.0, 3.0)
        assertEquals(3.0, topClamped)
    }

    @Test
    fun testConditionNegate() {
        val a = 5.0
        val flip = -1.0
        val flipped = conditionalNegate(a, flip)
        assertEquals(-a, flipped)
    }
}
