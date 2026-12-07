import { useState } from 'react';

import { Button } from '@osrd-project/ui-core';
import { TrainService, TrainServiceOccurrence, TrainSingle } from '@osrd-project/ui-icons';
import { useTranslation } from 'react-i18next';

import { useScenarioContext } from 'applications/operationalStudies/hooks/useScenarioContext';
import type { EditingTrainType } from 'reducers/osrdconf/types';

export type ItineraryModalFooterProps = {
  mode: 'new' | 'edit';
  trainType: EditingTrainType;
  onCancel: () => void;
  onSubmit: (trainType?: EditingTrainType) => void;
  isWorking: boolean;
};

export default function ItineraryModalFooter({
  mode,
  trainType,
  onCancel,
  onSubmit,
  isWorking,
}: ItineraryModalFooterProps) {
  const { t } = useTranslation('operational-studies', {
    keyPrefix: 'manageTrainSchedule.itineraryModal',
  });
  const { timetableType } = useScenarioContext();
  const [submittingType, setSubmittingType] = useState<EditingTrainType>();

  const handleSubmit = (type: EditingTrainType) => {
    setSubmittingType(type);
    onSubmit(type);
  };

  return (
    <div className="itinerary-modal-form-footer" data-testid="itinerary-modal-form-footer">
      <Button
        label={t('cancel')}
        variant="Cancel"
        size="medium"
        onClick={onCancel}
        testIdPrefix="close-itinerary-modal"
      />
      {mode === 'new' ? (
        <div className="itinerary-modal-submit-buttons">
          {timetableType !== 'HOURLY' && (
            <Button
              label={t('submit.addSingleTrain')}
              leadingIcon={<TrainSingle size="lg" />}
              variant="Primary"
              size="large"
              onClick={() => handleSubmit('uniqueTrain')}
              testIdPrefix="itinerary-modal-add-single-train-button"
              isLoading={submittingType === 'uniqueTrain' && isWorking}
            />
          )}
          <Button
            label={t('submit.addService')}
            leadingIcon={<TrainService size="lg" />}
            variant="Primary"
            size="large"
            onClick={() => handleSubmit('pacedTrain')}
            testIdPrefix="itinerary-modal-add-service-train-button"
            isLoading={submittingType === 'pacedTrain' && isWorking}
          />
        </div>
      ) : (
        <Button
          label={
            trainType === 'uniqueTrain'
              ? t('submit.editSingleTrain')
              : trainType === 'pacedTrain'
                ? t('submit.editService')
                : t('submit.editOccurrence')
          }
          leadingIcon={
            trainType === 'uniqueTrain' ? (
              <TrainSingle size="lg" />
            ) : trainType === 'pacedTrain' ? (
              <TrainService size="lg" />
            ) : (
              <TrainServiceOccurrence size="lg" />
            )
          }
          variant="Primary"
          size="large"
          onClick={onSubmit}
          testIdPrefix="itinerary-modal-edit-train-button"
          isLoading={isWorking}
        />
      )}
    </div>
  );
}
