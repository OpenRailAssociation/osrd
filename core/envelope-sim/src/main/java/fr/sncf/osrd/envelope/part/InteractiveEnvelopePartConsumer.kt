package fr.sncf.osrd.envelope.part

import fr.sncf.osrd.utils.SelfTypeHolder

/** An object capable of consuming integration steps. */
interface InteractiveEnvelopePartConsumer {
    /** Initializes the envelope part metadata */
    fun initEnvelopePart(position: Double, speed: Double, direction: Double): Boolean

    /** Returns the position of the last data point */
    val lastPos: Double

    /** Returns the speed of the last data point */
    val lastSpeed: Double

    /**
     * Adds an integration step to the result, computing the time delta using the previous step.
     *
     * @see .addStep
     */
    fun addStep(position: Double, speed: Double): Boolean

    /**
     * Adds an integration step to the result
     *
     * @return whether the consumer will accept any more steps
     */
    fun addStep(position: Double, speed: Double, timeDelta: Double): Boolean

    /** Sets an envelope part attribute */
    fun <T : SelfTypeHolder> setAttr(attr: T)

    /** Sets envelope part attributes */
    fun setAttrs(attrs: Iterable<SelfTypeHolder>)

    /** Runs some assertions on the constraints, to make sure there's no risk of infinite loops. */
    fun checkConstraints()
}
