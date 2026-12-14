package fr.sncf.osrd.envelope.part

import fr.sncf.osrd.utils.SelfTypeHolder

interface EnvelopePartConsumer {
    /** Initializes the envelope part */
    fun initEnvelopePart(position: Double, speed: Double, direction: Double)

    /**
     * Adds an integration step to the result, computing the time delta using the previous step.
     *
     * @see .addStep
     */
    fun addStep(position: Double, speed: Double)

    /** Adds an integration step to the result */
    fun addStep(position: Double, speed: Double, timeDelta: Double)

    /** Sets an envelope part attribute */
    fun <T : SelfTypeHolder> setAttr(attr: T)

    /** Sets envelope part attributes */
    fun setAttrs(attrs: Iterable<SelfTypeHolder>)
}
