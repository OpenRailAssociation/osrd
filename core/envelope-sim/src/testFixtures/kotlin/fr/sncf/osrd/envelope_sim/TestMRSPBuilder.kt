package fr.sncf.osrd.envelope_sim

import com.google.common.collect.ImmutableRangeMap
import com.google.common.collect.Range
import com.google.common.collect.RangeMap
import fr.sncf.osrd.envelope.Envelope
import fr.sncf.osrd.envelope.MRSPEnvelopeBuilder
import fr.sncf.osrd.envelope.part.EnvelopePart.Companion.generateTimes
import java.util.function.BiConsumer

object TestMRSPBuilder {
    /** Builds a constant speed MRSP for a given path */
    fun makeSimpleMRSP(context: EnvelopeSimContext, speed: Double): Envelope {
        return makeSimpleMRSP(
            context,
            ImmutableRangeMap.of(Range.open(0.0, context.path.length), speed),
        )
    }

    /** Builds an MRSP for a given path, with speeds given as ranges */
    fun makeSimpleMRSP(context: EnvelopeSimContext, speeds: RangeMap<Double, Double>): Envelope {
        val builder = MRSPEnvelopeBuilder()
        val maxSpeedRS = context.rollingStock.maxSpeed
        builder.addPart(
            generateTimes(
                listOf(EnvelopeProfile.CONSTANT_SPEED),
                doubleArrayOf(0.0, context.path.length),
                doubleArrayOf(maxSpeedRS, maxSpeedRS),
            ),
        )
        for (entry in speeds.asMapOfRanges().entries) builder.addPart(
            generateTimes(
                listOf(EnvelopeProfile.CONSTANT_SPEED),
                doubleArrayOf(entry.key.lowerEndpoint(), entry.key.upperEndpoint()),
                doubleArrayOf(entry.value, entry.value),
            ),
        )
        return builder.build()
    }

    /** Builds a funky MRSP for a given path */
    fun makeComplexMRSP(context: EnvelopeSimContext): Envelope {
        assert(context.path.length >= 100000) {
            "Path length must be greater than 100km to generate a complex MRSP"
        }
        val builder = MRSPEnvelopeBuilder()
        val maxSpeedRS = context.rollingStock.maxSpeed
        builder.addPart(
            generateTimes(
                listOf(EnvelopeProfile.CONSTANT_SPEED),
                doubleArrayOf(0.0, context.path.length),
                doubleArrayOf(maxSpeedRS, maxSpeedRS),
            ),
        )

        val addSpeedLimit = BiConsumer { positions: DoubleArray?, speeds: DoubleArray? ->
            builder.addPart(
                generateTimes(
                    listOf(EnvelopeProfile.CONSTANT_SPEED),
                    positions!!,
                    speeds!!,
                ),
            )
        }

        addSpeedLimit.accept(doubleArrayOf(0.0, 10000.0), doubleArrayOf(44.4, 44.4))
        addSpeedLimit.accept(doubleArrayOf(10000.0, 20000.0), doubleArrayOf(64.4, 64.4))
        addSpeedLimit.accept(doubleArrayOf(20000.0, 50000.0), doubleArrayOf(54.4, 54.4))
        addSpeedLimit.accept(doubleArrayOf(50000.0, 55000.0), doubleArrayOf(14.4, 14.4))
        addSpeedLimit.accept(doubleArrayOf(55000.0, 70000.0), doubleArrayOf(54.4, 54.4))
        addSpeedLimit.accept(doubleArrayOf(70000.0, 75000.0), doubleArrayOf(74.4, 74.4))
        addSpeedLimit.accept(doubleArrayOf(75000.0, context.path.length), doubleArrayOf(44.4, 44.4))
        return builder.build()
    }
}
