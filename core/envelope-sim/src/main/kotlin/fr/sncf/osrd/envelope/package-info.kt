/**
 * <h2>Overview</h2>
 *
 * Envelopes are a framework for working with position / speed curves, with constant acceleration
 * between each point. This isn't as simple as it may seem, as acceleration works over time, and the
 * envelopes work over space.
 *
 * * Envelopes and envelope parts are immutable.
 * * Envelopes are a sequence of envelope parts.
 * * Each envelope part is a continuous space speed curve, with monotonically increasing position.
 * * Each envelope part must start in space where the previous part stopped.
 * * Envelope parts can be seen as a sequence of steps.
 * * Each step takes a given time, moves forward in space, and has a start and an end speed.
 * * The contiguous ends for the envelope parts must have the same speed for the envelope to be
 *   continuous.
 *
 * <h2>Intended usage</h2>
 *
 * Envelope are meant to:
 *
 * * Represent the most constraining speed for a vehicle.
 * * Be used to calculate intermediate running times inside a simulation.
 * * Store the result of simulations.
 *
 * Overlays can be used to add a lower speed region to an envelope. For example, an existing
 * envelope can be overlayed with a braking curve to a signal, as well as an acceleration curve
 * starting from the signal and stopping where the curve meets another envelope part.
 *
 * <h2>Features</h2>
 *
 * * An envelope can be built from a set of overlapping envelope parts, which are interpreted as a
 *   set of constraints: [MRSPEnvelopeBuilder]
 * * An envelope can be be overlayed with a new envelope part: [ ]
 * * Each envelope part can store arbitrary metadata: [fr.sncf.osrd.utils.SelfTypeHolder]
 */
package fr.sncf.osrd.envelope
