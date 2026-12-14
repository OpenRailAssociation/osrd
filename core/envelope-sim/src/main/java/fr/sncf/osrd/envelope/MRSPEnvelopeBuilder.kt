package fr.sncf.osrd.envelope

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope.part.EnvelopePart
import fr.sncf.osrd.envelope.part.EnvelopePartBuilder
import fr.sncf.osrd.utils.SelfTypeHolder

/** Given a set of overlapping envelope parts, this structure finds the minimum speed envelope. */
class MRSPEnvelopeBuilder {
    // Input
    private val changes: ArrayList<EnvelopeChange> = ArrayList<EnvelopeChange>()

    // Builder internals
    private var currentMinPart: EnvelopePart? = null
    private var currentMinSpeed = Double.POSITIVE_INFINITY

    private val buildResult = ArrayList<EnvelopePart>()
    private var currentPartBuilder: EnvelopePartBuilder? = null
    private val activeParts = ArrayList<EnvelopePart>()
    private var changeIndex = 0

    internal enum class EnvelopeChangeType(val priority: Int) {
        BEGIN(0),
        END(1),
    }

    enum class LimitKind : SelfTypeHolder {
        SPEED_LIMIT,
        TRAIN_LIMIT,
        SAFETY_APPROACH_SPEED;

        override val selfType: Class<out SelfTypeHolder> = LimitKind::class.java
    }

    @SuppressFBWarnings(
        value = ["EQ_COMPARETO_USE_OBJECT_EQUALS"],
        justification = "This class has a natural ordering that is inconsistent with equals",
    )
    private class EnvelopeChange(
        val position: Double,
        val part: EnvelopePart,
        val type: EnvelopeChangeType,
    ) : Comparable<EnvelopeChange> {
        override fun compareTo(other: EnvelopeChange): Int {
            val offDelta = position.compareTo(other.position)
            if (offDelta != 0) return offDelta
            return type.priority.compareTo(other.type.priority)
        }
    }

    /** Add an envelope part to the envelope */
    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    fun addPart(part: EnvelopePart): MRSPEnvelopeBuilder {
        assert(part.stepCount() == 1)
        assert(part.minSpeed == part.maxSpeed)
        changes.add(EnvelopeChange(part.beginPos, part, EnvelopeChangeType.BEGIN))
        changes.add(EnvelopeChange(part.endPos, part, EnvelopeChangeType.END))
        return this
    }

    private fun flushResultPart() {
        if (currentPartBuilder == null) return
        if (currentPartBuilder!!.isEmpty) return
        buildResult.add(currentPartBuilder!!.build())
        currentPartBuilder = null
    }

    private fun newResultPart(
        newMinPart: EnvelopePart,
        initialPosition: Double,
        initialSpeed: Double,
    ) {
        flushResultPart()
        currentPartBuilder = EnvelopePartBuilder()
        currentPartBuilder!!.initEnvelopePart(initialPosition, initialSpeed, 1.0)
        currentPartBuilder!!.setAttrs(newMinPart.getAttrs().values)
    }

    /** Build the envelope from all the given parts. This function should be call only once. */
    fun build(): Envelope {
        // this algorithm only works on constant speed envelope parts.
        // we sort the beginning and end of each envelope part
        assert(changeIndex == 0)
        changes.sort()
        while (changeIndex < changes.size) {
            val currentPosition = changes[changeIndex].position
            processCurveEnds(currentPosition)
            processCurveStarts(currentPosition)
            updateMinPart(currentPosition)
        }
        return Envelope(buildResult.toTypedArray())
    }

    private fun updateMinPart(currentPosition: Double) {
        if (activeParts.isEmpty()) {
            assert(currentMinPart == null)
            return
        }

        // find the minimum curve
        val oldMinSpeed = currentMinSpeed
        val oldMinPart = currentMinPart
        currentMinSpeed = Double.POSITIVE_INFINITY
        for (env in activeParts) {
            val envSpeed = env.minSpeed
            if (envSpeed >= currentMinSpeed) continue

            currentMinSpeed = envSpeed
            currentMinPart = env
        }

        if (oldMinPart === currentMinPart) return

        /* Terminate the old min part if a new one starts below it
         *  A ---------- B
         *        C ---------- D
         *        ^
         */
        if (oldMinPart != null) currentPartBuilder!!.addStep(currentPosition, oldMinSpeed)
        checkNotNull(currentMinPart)
        newResultPart(currentMinPart!!, currentPosition, currentMinSpeed)
    }

    private fun processCurveStarts(currentPosition: Double) {
        while (changeIndex < changes.size) {
            val change = changes[changeIndex]
            if (change.type != EnvelopeChangeType.BEGIN || change.position > currentPosition) return
            activeParts.add(change.part)
            changeIndex++
        }
    }

    private fun processCurveEnds(currentPosition: Double) {
        while (changeIndex < changes.size) {
            val change = changes[changeIndex]
            if (change.type != EnvelopeChangeType.END || change.position > currentPosition) return
            activeParts.remove(change.part)

            // if the current min part ends, finalize it in the output as well
            if (change.part === currentMinPart) {
                checkNotNull(currentMinPart)
                currentPartBuilder!!.addStep(currentPosition, currentMinSpeed)
                flushResultPart()
                currentMinPart = null
            }
            changeIndex++
        }
    }
}
