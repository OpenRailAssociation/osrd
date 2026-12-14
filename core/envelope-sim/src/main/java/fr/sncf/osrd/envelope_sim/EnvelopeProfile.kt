package fr.sncf.osrd.envelope_sim

import fr.sncf.osrd.utils.SelfTypeHolder

/**
 * The shape of an envelope part. Please DO NOT add new items to this enum, and create new attribute
 * types instead.
 */
enum class EnvelopeProfile : SelfTypeHolder {
    ACCELERATING,
    CONSTANT_SPEED,
    CATCHING_UP,
    COASTING,
    BRAKING;

    override val selfType: Class<out SelfTypeHolder?>
        get() = EnvelopeProfile::class.java
}
