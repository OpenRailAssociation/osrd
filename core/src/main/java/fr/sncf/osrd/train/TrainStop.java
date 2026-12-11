package fr.sncf.osrd.train;

import fr.sncf.osrd.api.StepType;
import fr.sncf.osrd.railjson.schema.schedule.RJSTrainStop.RJSReceptionSignal;
import fr.sncf.osrd.utils.jacoco.ExcludeFromGeneratedCodeCoverage;
import java.util.Collection;
import java.util.Objects;

public class TrainStop {
    public double position;
    public double duration;
    public RJSReceptionSignal receptionSignal;
    public Collection<StepType> stepTypes;

    public TrainStop(
            double position, double duration, RJSReceptionSignal receptionSignal, Collection<StepType> stepTypes) {
        this.position = position;
        this.duration = duration;
        this.receptionSignal = receptionSignal;
        this.stepTypes = stepTypes;
    }

    public boolean isStop() {
        return stepTypes.stream().anyMatch(StepType::isStop);
    }

    public boolean isInput() {
        return stepTypes.stream().anyMatch(StepType::isInput);
    }

    @Override
    @ExcludeFromGeneratedCodeCoverage
    public boolean equals(Object o) {
        if (this == o) return true;
        if (o == null || getClass() != o.getClass()) return false;
        TrainStop trainStop = (TrainStop) o;
        return Double.compare(trainStop.position, position) == 0 && Double.compare(trainStop.duration, duration) == 0;
    }

    @Override
    public String toString() {
        return "TrainStop{" + "position="
                + position + ", duration="
                + duration + ", receptionSignal="
                + receptionSignal + '}';
    }

    @Override
    public int hashCode() {
        return Objects.hash(position, duration);
    }
}
