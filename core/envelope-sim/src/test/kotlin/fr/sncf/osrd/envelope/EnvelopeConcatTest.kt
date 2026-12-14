package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.Envelope.Companion.make
import java.util.function.Function
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class EnvelopeConcatTest {
    @Test
    fun testSingleEnvelope() {
        val envelope =
            make(
                EnvelopeTestUtils.generateTimes(doubleArrayOf(0.0, 1.0), doubleArrayOf(1.0, 1.0)),
                EnvelopeTestUtils.generateTimes(doubleArrayOf(1.0, 2.0), doubleArrayOf(1.0, 1.0)),
            )
        val concatenated = EnvelopeConcat.from(listOf(envelope))

        // List of functions to call, they should return the same result for the envelope and the
        // concatenated version
        val functions =
            listOf(
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFrom(0.0)
                },
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFrom(1.0)
                },
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFrom(2.0)
                },
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFromUS(1.5) / 1000.0
                },
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFromClamp(-1.0)
                },
                Function { envelope: EnvelopeTimeInterpolate ->
                    envelope.interpolateDepartureFromClamp(0.5)
                },
                Function { envelope: EnvelopeTimeInterpolate -> envelope.beginPos },
                Function { envelope: EnvelopeTimeInterpolate -> envelope.endPos },
                Function { envelope: EnvelopeTimeInterpolate -> envelope.totalTime },
            )

        for (f in functions) Assertions.assertEquals(f.apply(envelope), f.apply(concatenated))
        assertEquals(envelope.iteratePoints(), concatenated.iteratePoints())
    }

    @Test
    fun testTwoEnvelopes() {
        val envelopes =
            listOf(
                make(
                    EnvelopeTestUtils.generateTimes(
                        doubleArrayOf(0.0, 1.0),
                        doubleArrayOf(1.0, 2.0),
                    ),
                    EnvelopeTestUtils.generateTimes(
                        doubleArrayOf(1.0, 2.0),
                        doubleArrayOf(2.0, 3.0),
                    ),
                ),
                make(
                    EnvelopeTestUtils.generateTimes(
                        doubleArrayOf(0.0, 1.0),
                        doubleArrayOf(3.0, 4.0),
                    ),
                    EnvelopeTestUtils.generateTimes(
                        doubleArrayOf(1.0, 2.0),
                        doubleArrayOf(4.0, 5.0),
                    ),
                ),
            )
        val concatenated = EnvelopeConcat.from(envelopes)
        val firstEnvelopeTime = envelopes[0].totalTime
        val secondEnvelopeTime = envelopes[1].totalTime

        assertEquals(
            firstEnvelopeTime + envelopes[1].interpolateDepartureFrom(1.0),
            concatenated.interpolateDepartureFrom(3.0),
        )
        assertEquals(0.0, concatenated.beginPos)
        assertEquals(4.0, concatenated.endPos)
        assertEquals(firstEnvelopeTime + secondEnvelopeTime, concatenated.totalTime)

        val points = concatenated.iteratePoints()
        val firstPoint = points.first()
        val lastPoint = points.last()
        assertEquals(0.0, firstPoint.time)
        assertEquals(0.0, firstPoint.position)
        assertEquals(1.0, firstPoint.speed)
        assertEquals(firstEnvelopeTime, secondEnvelopeTime, lastPoint.time)
        assertEquals(4.0, lastPoint.position)
        assertEquals(5.0, lastPoint.speed)
    }
}
