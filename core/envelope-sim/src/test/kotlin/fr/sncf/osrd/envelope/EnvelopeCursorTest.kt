package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.Envelope.Companion.make
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class EnvelopeCursorTest {
    @Test
    fun forwardTest() {
        val cursor = EnvelopeCursor.forward(FLAT_ENVELOPE)
        assertEquals(1.0, cursor.getPosition())
        assertEquals(0, cursor.getPartIndex())
        assertEquals(0, cursor.getStepIndex())
        assertEquals(2.0, cursor.getStepLength())
        var lastRevision = cursor.revision

        assertTrue(cursor.findPosition(2.0))
        assertNotEquals(lastRevision, cursor.revision)
        lastRevision = cursor.revision
        assertEquals(2.0, cursor.getPosition())
        assertEquals(0, cursor.getPartIndex())
        assertEquals(0, cursor.getStepIndex())

        cursor.findPartTransition { prevPos, _, _, _ -> prevPos == 6.0 }
        assertNotEquals(lastRevision, cursor.revision)
        lastRevision = cursor.revision
        assertEquals(6.0, cursor.getPosition())
        assertEquals(1, cursor.getPartIndex())
        assertEquals(0, cursor.getStepIndex())

        assertTrue(cursor.nextPart())
        assertNotEquals(lastRevision, cursor.revision)
        assertEquals(6.0, cursor.getPosition())
        assertEquals(2, cursor.getPartIndex())
        assertEquals(0, cursor.getStepIndex())

        assertFalse(cursor.findPart { _ -> false })
        assertTrue(cursor.hasReachedEnd())
    }

    @Test
    fun backwardTest() {
        val cursor = EnvelopeCursor.backward(FLAT_ENVELOPE)
        assertEquals(10.0, cursor.getPosition())
        assertEquals(2, cursor.getPartIndex())
        assertEquals(1, cursor.getStepIndex())
        var lastRevision = cursor.revision

        assertTrue(cursor.findPosition(9.0))
        assertNotEquals(lastRevision, cursor.revision)
        lastRevision = cursor.revision
        assertEquals(9.0, cursor.getPosition())
        assertEquals(2, cursor.getPartIndex())
        assertEquals(1, cursor.getStepIndex())

        cursor.findPartTransition { prevPos, _, _, _ -> prevPos == 4.0 }
        assertNotEquals(lastRevision, cursor.revision)
        lastRevision = cursor.revision
        assertEquals(4.0, cursor.getPosition())
        assertEquals(1, cursor.getPartIndex())
        assertEquals(0, cursor.getStepIndex())

        assertTrue(cursor.nextPart())
        assertNotEquals(lastRevision, cursor.revision)
        assertEquals(4.0, cursor.getPosition())
        assertEquals(0, cursor.getPartIndex())
        assertEquals(1, cursor.getStepIndex())

        assertFalse(cursor.findPart { _ -> false })
        assertTrue(cursor.hasReachedEnd())
    }

    companion object {
        val FLAT_ENVELOPE: Envelope =
            make(
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(1.0, 3.0, 4.0),
                    doubleArrayOf(4.0, 4.0, 4.0),
                ),
                EnvelopeTestUtils.generateTimes(doubleArrayOf(4.0, 6.0), doubleArrayOf(4.0, 4.0)),
                EnvelopeTestUtils.generateTimes(
                    doubleArrayOf(6.0, 8.0, 10.0),
                    doubleArrayOf(4.0, 4.0, 4.0),
                ),
            )
    }
}
