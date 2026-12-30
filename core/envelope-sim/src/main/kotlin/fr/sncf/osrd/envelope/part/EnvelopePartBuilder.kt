package fr.sncf.osrd.envelope.part

import com.carrotsearch.hppc.DoubleArrayList
import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import fr.sncf.osrd.envelope.EnvelopePhysics.interpolateStepTime
import fr.sncf.osrd.utils.SelfTypeHolder
import kotlin.Boolean
import kotlin.Int
import kotlin.assert

class EnvelopePartBuilder : EnvelopePartConsumer {
    private val positions: DoubleArrayList = DoubleArrayList()
    private val speeds: DoubleArrayList = DoubleArrayList()
    private val times: DoubleArrayList = DoubleArrayList()
    private val attrs: MutableMap<Class<out SelfTypeHolder>, SelfTypeHolder> = HashMap()
    private var direction: Double = Double.NaN

    private var lastPos = 0.0
    private var lastSpeed = 0.0

    val isEmpty: Boolean
        get() = positions.size() < 2

    private fun addPoint(position: Double, speed: Double) {
        this.positions.add(position)
        this.speeds.add(speed)
        this.lastPos = position
        this.lastSpeed = speed
    }

    override fun initEnvelopePart(position: Double, speed: Double, direction: Double) {
        assert(this.isEmpty)
        addPoint(position, speed)
        this.direction = direction
    }

    /** Add a point to the envelope part, computing the step time */
    override fun addStep(position: Double, speed: Double) {
        val stepTime = interpolateStepTime(lastPos, position, lastSpeed, speed)
        addStep(position, speed, stepTime)
    }

    /** Add a point to the envelope part */
    @SuppressFBWarnings("FE_FLOATING_POINT_EQUALITY")
    override fun addStep(position: Double, speed: Double, timeDelta: Double) {
        assert(times.size() == positions.size() - 1)
        if (position == lastPos && speed == lastSpeed) {
            assert(timeDelta == 0.0)
            return
        }

        addPoint(position, speed)
        times.add(timeDelta)
    }

    override fun <T : SelfTypeHolder> setAttr(attr: T) {
        attrs[attr.selfType] = attr
    }

    override fun setAttrs(attrs: Iterable<SelfTypeHolder>) {
        for (attr in attrs) this@EnvelopePartBuilder.attrs[attr.selfType] = attr
    }

    /** Creates an envelope part */
    fun build(): EnvelopePart {
        assert(!direction.isNaN())
        val positions = this.positions.toArray()
        val speeds = this.speeds.toArray()
        val times = this.times.toArray()
        if (direction < 0) {
            positions.reverse()
            speeds.reverse()
            times.reverse()
        }
        return EnvelopePart(attrs, positions, speeds, times)
    }

    /** Return the number of steps currently in the envelope part builder */
    fun stepCount(): Int {
        return times.size()
    }
}
