package fr.sncf.osrd.stdcm.preprocessing.interfaces

import fr.sncf.osrd.conflicts.RequirementId
import fr.sncf.osrd.path.interfaces.PhysicsPath
import fr.sncf.osrd.stdcm.infra_exploration.InfraExplorerWithEnvelope
import fr.sncf.osrd.utils.units.Offset
import java.util.Objects

/** Abstract interface used to request the availability of path sections */
interface BlockAvailabilityInterface {
    /**
     * Request availability information about a section of the path.
     *
     * Can return either an instance of either type:
     * * Available: the section is available
     * * Unavailable: the section isn't available
     * * NotEnoughLookahead: the train path needs to extend further, it depends on a directional
     *   choice
     *
     * More details are given in the instances.
     *
     * We are only interested in what happens during the time when the head of the train is in the
     * given section. It's expressed as a path segment because it's the more convenient way to input
     * it, but it should actually be seen as a time segment. Conflicts can be reported during that
     * time in other places, but anything that happens when the train's head isn't in the given path
     * segment is not reported.
     *
     * Note: every position refers to the position of the head of the train. The implementation of
     * BlockAvailabilityInterface must account for train length, sight distance, and similar
     * factors.
     *
     * @param infraExplorer describes the path and envelope of the train
     * @param startOffset Start of the section to check for availability, as an offset from the
     *   start of the path
     * @param endOffset End of the section to check for availability, as an offset from the start of
     *   the path
     * @param startTime Time at which the train is at `startOffset`.
     * @return An Availability instance.
     */
    fun getAvailability(
        infraExplorer: InfraExplorerWithEnvelope,
        startOffset: Offset<PhysicsPath>,
        endOffset: Offset<PhysicsPath>,
        startTime: Double,
    ): Availability

    /** Represents the availability of the requested section */
    sealed class Availability

    /**
     * The requested section is available.
     *
     * For example: a train enter the section at t=10, sees a signal 42s after entering the section,
     * and the signal is green until t=100. The result would be:
     * * maximumDelay = 100 - 42 - 10 = 48
     * * timeOfNextConflict = 100
     */
    data class Available(
        /** The train can use the section now and up to `maximumDelay` later without conflict */
        val maximumDelay: Double,
        /** Earliest time any resource used by the train is reused by another one */
        val timeOfNextConflict: Double,
    ) : Availability()

    /** The requested section isn't available yet */
    class Unavailable(
        /** Minimum delay to add to the departure time to avoid any conflict */
        val duration: Double,
        /**
         * Lazy value of `firstConflictOffset`: it's expensive to compute, and only used in
         * post-processing.
         */
        val lazyFirstConflictOffset: Lazy<Offset<PhysicsPath>>,
        /**
         * Describes the causes for this conflict. [Unavailable] describes how much delay we need to
         * add to reach a conflict-free opening: there may be more than one other train or work
         * schedule per instance.
         */
        val causes: List<ConflictCause>,
    ) : Availability() {
        constructor(
            duration: Double,
            firstConflictOffset: Offset<PhysicsPath>,
            causes: List<ConflictCause>,
        ) : this(duration, lazyOf(firstConflictOffset), causes)

        /**
         * Exact offset of the first conflict encountered. It's always an offset that delimits an
         * unavailable section.
         *
         * It's either the offset where we start using a resource before it's available, or the
         * offset where the train would have released a resource it has kept for too long.
         */
        val firstConflictOffset: Offset<PhysicsPath>
            get() = lazyFirstConflictOffset.value

        override fun equals(other: Any?): Boolean {
            return other is Unavailable &&
                duration == other.duration &&
                firstConflictOffset == other.firstConflictOffset &&
                causes == other.causes
        }

        override fun hashCode(): Int {
            return Objects.hash(duration, firstConflictOffset, causes)
        }

        override fun toString(): String {
            return "Unavailable(duration=$duration, firstConflictOffset=$firstConflictOffset, " +
                "causes=$causes)"
        }
    }

    data class ConflictCause(
        /** Describes the actual conflicting object. */
        val cause: RequirementId,
        /** How much delay we needed to add to avoid this specific conflict. */
        val duration: Double,
    )

    /**
     * This is thrown when the availability of the requested section can't be determined, the path
     * needs to extend further. The availability depends on the block taken by the train after the
     * end of the given path.
     */
    class NotEnoughLookaheadError : RuntimeException()
}
