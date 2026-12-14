package fr.sncf.osrd.envelope_sim

object SimpleContextBuilder {
    const val TIME_STEP: Double = 4.0

    /** Creates a simple envelope sim context from a length, constant slope, and time step */
    /** Creates a simple envelope sim context from a length and a constant slope */
    @JvmOverloads
    fun makeSimpleContext(
        length: Double,
        slope: Double,
        timeStep: Double = TIME_STEP,
    ): EnvelopeSimContext {
        val testRollingStock = SimpleRollingStock.STANDARD_TRAIN
        val testPath = FlatPath(length, slope)
        return EnvelopeSimContext(
            testRollingStock,
            testPath,
            timeStep,
            SimpleRollingStock.LINEAR_EFFORT_CURVE_MAP,
        )
    }
}
