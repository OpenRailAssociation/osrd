package fr.sncf.osrd.envelope_utils

import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class DoubleBinarySearchTest {
    @Test
    fun increasingTest() {
        val search = DoubleBinarySearch(0.0, 10.0, 4.0, 0.001, false)
        var i = 0
        while (i < 1000 && !search.isComplete) {
            val input = search.input
            val output = input * input * input
            search.feedback(output)
            i++
        }
        Assertions.assertTrue(search.isComplete)
        Assertions.assertEquals(1.59, search.result, 0.01)
    }

    @Test
    fun decreasingTest() {
        val search = DoubleBinarySearch(0.0, 10.0, 0.0, 0.001, true)
        var i = 0
        while (i < 1000 && !search.isComplete) {
            val input = search.input
            val output = 4 - input * input * input
            search.feedback(output)
            i++
        }
        Assertions.assertTrue(search.isComplete)
        Assertions.assertEquals(1.59, search.result, 0.01)
    }
}
