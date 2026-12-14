package fr.sncf.osrd.envelope

import fr.sncf.osrd.envelope.part.EnvelopePartConsumer
import fr.sncf.osrd.utils.SelfTypeHolder

class NullEnvelopePartConsumer : EnvelopePartConsumer {
    override fun initEnvelopePart(position: Double, speed: Double, direction: Double) {}

    override fun addStep(position: Double, speed: Double) {}

    override fun addStep(position: Double, speed: Double, timeDelta: Double) {}

    override fun <T : SelfTypeHolder> setAttr(attr: T) {}

    override fun setAttrs(attrs: Iterable<SelfTypeHolder>) {}
}
