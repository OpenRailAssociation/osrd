package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.EnvelopePhysics.intersectSteps
import org.junit.jupiter.api.Assertions
import org.junit.jupiter.api.Test

class EnvelopeIntersectionTest {
    /** Test intersecting a deceleration with an acceleration */
    @Test
    fun testAccDecIntersection() {
        val intersection = intersectSteps(1.0, 0.0, 10.0, 6.0, 0.0, 3.46, 3.0, 0.0)
        Assertions.assertEquals(2.0, intersection.position, 0.01)
        Assertions.assertEquals(2.0, intersection.speed, 0.01)
    }

    @Test
    fun testDecDecIntersection() {
        val intersection = intersectSteps(0.0, 3.16, 3.33, 0.0, 0.0, 3.46, 3.0, 0.0)
        Assertions.assertEquals(2.0, intersection.position, 0.01)
        Assertions.assertEquals(2.0, intersection.speed, 0.01)
    }

    @Test
    fun testAccAccIntersection() {
        val intersection = intersectSteps(0.67, 0.0, 4.0, 3.16, 1.0, 0.0, 4.0, 3.46)
        Assertions.assertEquals(2.0, intersection.position, 0.01)
        Assertions.assertEquals(2.0, intersection.speed, 0.01)
    }

    @Test
    fun testConstDecIntersection() {
        val intersection = intersectSteps(0.0, 2.0, 4.0, 2.0, 0.0, 3.46, 3.0, 0.0)
        Assertions.assertEquals(2.0, intersection.position, 0.01)
        Assertions.assertEquals(2.0, intersection.speed, 0.01)
    }

    @Test
    fun testDecConstIntersection() {
        val intersection = intersectSteps(0.0, 3.16, 3.33, 0.0, 0.0, 2.0, 4.0, 2.0)
        Assertions.assertEquals(2.0, intersection.position, 0.01)
        Assertions.assertEquals(2.0, intersection.speed, 0.01)
    }
}
