package fr.sncf.osrd.envelope_utils

import kotlin.math.abs

/**
 * This class is used as follows:
 * <pre>
 *      var search = new DoubleBinarySearch(0, 10, 4, 0.001);
 *      while (!search.isComplete) {
 *          var input = search.input;
 *          var output = input * input * input;
 *          search.feedback(output);
 *      }
 * </pre>
 */
class DoubleBinarySearch(
    /** The current low bound estimate */
    private var lowBound: Double,
    /** The current high bound estimate */
    private var highBound: Double,
    /** The target output value */
    val target: Double,
    /** The acceptable distance to the target */
    val targetErrorMargin: Double,
    decreasing: Boolean,
) {
    /**
     * The current input, which is kept in sync to the middle point between lowBound and highBound
     */
    var input: Double = estimateInput(lowBound, highBound)
        private set

    /** Positive if increasing, negative if decreasing */
    private val direction: Double = (if (decreasing) -1 else 1).toDouble()

    /** Whether the search is complete */
    var isComplete = false
        private set

    /** Whether we have lowered the high bound at least once */
    private var hasLoweredHighBound = false

    /** Whether we have raised the low bound at least once */
    private var hasRaisedLowBound = false

    val result: Double
        /** Return the result of the binary search (the input which satisfied the goal) */
        get() {
            assert(isComplete)
            return input
        }

    /** Feeds back the output of the tested function for the current input */
    fun feedback(output: Double) {
        assert(!isComplete)

        val delta = output - target
        if (abs(delta) <= targetErrorMargin) {
            isComplete = true
            return
        }

        if (DoubleUtils.conditionalNegate(delta, direction) < 0) {
            lowBound = input
            hasRaisedLowBound = true
        } else {
            highBound = input
            hasLoweredHighBound = true
        }

        this.input = estimateInput(lowBound, highBound)
    }

    /** Returns true if we have lowered the high bound at least once */
    fun hasLoweredHighBound(): Boolean {
        return hasLoweredHighBound
    }

    /** Returns true if we have raised the low bound at least once */
    fun hasRaisedLowBound(): Boolean {
        return hasRaisedLowBound
    }

    /** Returns an input estimate */
    private fun estimateInput(lowBound: Double, highBound: Double): Double {
        return (lowBound + highBound) / 2
    }
}
