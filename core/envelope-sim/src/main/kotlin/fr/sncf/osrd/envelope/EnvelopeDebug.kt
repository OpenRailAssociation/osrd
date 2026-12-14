package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope_utils.ExcludeFromGeneratedCodeCoverage
import fr.sncf.osrd.envelope_utils.SwingUtils
import javax.swing.JPanel
import org.math.plot.Plot2DPanel

@ExcludeFromGeneratedCodeCoverage
object EnvelopeDebug {
    private fun plotEnvelope(plot: Plot2DPanel, envelope: Envelope, envelopeName: String?) {
        for (i in 0..<envelope.size()) {
            val lineName = String.format("%s.parts[%d]", envelopeName, i)
            val part = envelope.get(i)
            val positions =
                part.getPositions().stream().mapToDouble { obj: Double? -> obj!! }.toArray()
            val speeds = part.getSpeeds().stream().mapToDouble { obj: Double? -> obj!! }.toArray()
            plotArrays(plot, lineName, positions, speeds)
        }
    }

    private fun plotEnvelopeSpaceTime(
        plot: Plot2DPanel,
        envelope: Envelope,
        envelopeName: String?,
        startTime: Double,
    ) {
        var startTime = startTime
        for (i in 0..<envelope.size()) {
            val lineName = String.format("%s.parts[%d]", envelopeName, i)
            val part = envelope.get(i)
            val positions =
                part.getPositions().stream().mapToDouble { obj: Double? -> obj!! }.toArray()
            val times = DoubleArray(part.pointCount())
            for (pointIndex in 0..<part.pointCount()) times[pointIndex] =
                startTime + part.getTotalTimeUS(pointIndex) / 1000000.0
            plotArrays(plot, lineName, times, positions)
            startTime += part.totalTimeUS / 1000000.0
        }
    }

    private fun plotArrays(plot: Plot2DPanel, lineName: String?, xs: DoubleArray, ys: DoubleArray) {
        // workaround https://github.com/yannrichet/jmathplot/issues/5
        var xs = xs
        var ys = ys
        assert(xs.size == ys.size)
        if (xs.size == 2) {
            val newXs = doubleArrayOf(xs[0], ys[0])
            val newYs = doubleArrayOf(xs[1], ys[1])
            xs = newXs
            ys = newYs
        }
        plot.addLinePlot(lineName, xs, ys)
    }

    /** Creates a plot panel for this envelope */
    fun plotPanel(envelope: Envelope): JPanel {
        // create your PlotPanel (you can use it as a JPanel)
        val plot = Plot2DPanel()

        // add a line plot to the PlotPanel
        plotEnvelope(plot, envelope, "")

        return plot
    }

    /** Shows an interactive plot of the envelope */
    fun plot(envelope: Envelope) {
        SwingUtils.debugPanel("Envelope") { plotPanel(envelope) }
    }

    /**
     * Enables showing multiple envelopes on the same graph:
     * <pre>
     * EnvelopeDebug.plotBuilder()
     * .add(doubleCappedEnvelope, "double_capped")
     * .add(cappedEnvelope, "capped")
     * .plot();
     * </pre> *
     */
    fun plotBuilder(): PlotBuilder {
        return PlotBuilder()
    }

    /** A tool to plot multiple envelopes in the same graph */
    @ExcludeFromGeneratedCodeCoverage
    class PlotBuilder {
        private val envelopes = ArrayList<Envelope?>()
        private val names = ArrayList<String?>()
        private val departureTimes = ArrayList<Double?>()

        /** Add an envelope to the plot, specifying start time (only used in space-time charts) */
        /** Add an envelope to the plot */
        @JvmOverloads
        fun add(envelope: Envelope?, name: String?, departureTime: Double = 0.0): PlotBuilder {
            envelopes.add(envelope)
            names.add(name)
            departureTimes.add(departureTime)
            return this
        }

        /** Build and show the plot */
        fun plot() {
            SwingUtils.debugPanel("Envelope") {
                val plot = Plot2DPanel()
                for (i in envelopes.indices) plotEnvelope(plot, envelopes[i]!!, names[i])
                plot
            }
        }

        /**
         * Build and show the plot, showing time on the horizontal axis and position on the vertical
         * axis
         */
        fun plotSpaceTime() {
            SwingUtils.debugPanel("Envelope") {
                val plot = Plot2DPanel()
                for (i in envelopes.indices) plotEnvelopeSpaceTime(
                    plot,
                    envelopes[i]!!,
                    names[i],
                    departureTimes[i]!!,
                )
                plot
            }
        }
    }
}
