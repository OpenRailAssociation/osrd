package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.Envelope.Companion.make
import fr.sncf.osrd.envelope.EnvelopeTestUtils.TestAttr
import org.junit.jupiter.api.Test

internal class MRSPEnvelopeBuilderTest {
    @Test
    fun disjointGapFreeLimits() {
        /*
         *  +--------+        +-------+
         *           +--------+
         */
        val ep1 = EnvelopeTestUtils.makeFlatPart(TestAttr.A, 0.0, 1.0, 2.0)
        val ep2 = EnvelopeTestUtils.makeFlatPart(TestAttr.B, 1.0, 2.0, 1.0)
        val ep3 = EnvelopeTestUtils.makeFlatPart(TestAttr.C, 2.0, 3.0, 2.0)

        val envelope = MRSPEnvelopeBuilder().addPart(ep1).addPart(ep2).addPart(ep3).build()

        val expectedEnvelope = make(ep1, ep2, ep3)
        EnvelopeTestUtils.assertEquals(expectedEnvelope, envelope, 0.001)
    }

    @Test
    fun overlappingLimits() {
        /*
         *  +-----------------------------+
         *        +-----------+
         *              +-----------+
         *  0     1     2     3     4     5
         */
        val ep1 = EnvelopeTestUtils.makeFlatPart(TestAttr.A, 0.0, 5.0, 3.0)
        val ep2 = EnvelopeTestUtils.makeFlatPart(TestAttr.B, 1.0, 3.0, 2.0)
        val ep3 = EnvelopeTestUtils.makeFlatPart(TestAttr.C, 2.0, 4.0, 1.0)

        val envelope = MRSPEnvelopeBuilder().addPart(ep1).addPart(ep2).addPart(ep3).build()

        /*
         *  +-----+                 +-----+
         *        +-----+
         *              +-----------+
         *  0     1     2     3     4     5
         */
        val expectedEnvelope =
            make(
                EnvelopeTestUtils.makeFlatPart(TestAttr.A, 0.0, 1.0, 3.0),
                EnvelopeTestUtils.makeFlatPart(TestAttr.B, 1.0, 2.0, 2.0),
                EnvelopeTestUtils.makeFlatPart(TestAttr.C, 2.0, 4.0, 1.0),
                EnvelopeTestUtils.makeFlatPart(TestAttr.A, 4.0, 5.0, 3.0),
            )
        EnvelopeTestUtils.assertEquals(expectedEnvelope, envelope, 0.001)
    }

    @Test
    fun overlappingSameSpeedLimits() {
        /*
         *  +-----+=====+-----+
         *  0     1     2     3
         */
        val ep1 = EnvelopeTestUtils.makeFlatPart(TestAttr.A, 0.0, 2.0, 2.0)
        val ep2 = EnvelopeTestUtils.makeFlatPart(TestAttr.B, 1.0, 3.0, 2.0)

        val envelope = MRSPEnvelopeBuilder().addPart(ep1).addPart(ep2).build()

        /*
         *  +-----------+-----+
         *  0     1     2     3
         *
         *          OR
         *  +-----+-----------+
         *  0     1     2     3
         *
         * Both are valid, but we ensure the current implementation's behavior does not change.
         * It does not matter, if this breaks because the implementation changed, you can test for
         * the other case.
         */
        val expectedEnvelope =
            make(
                EnvelopeTestUtils.makeFlatPart(TestAttr.A, 0.0, 2.0, 2.0),
                EnvelopeTestUtils.makeFlatPart(TestAttr.B, 2.0, 3.0, 2.0),
            )
        EnvelopeTestUtils.assertEquals(expectedEnvelope, envelope, 0.001)
    }
}
