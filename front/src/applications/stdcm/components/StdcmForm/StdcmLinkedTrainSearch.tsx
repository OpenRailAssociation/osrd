import { useState } from 'react';

import { DatePicker, Input } from '@osrd-project/ui-core';
import { ArrowDown, ArrowUp, Gear } from '@osrd-project/ui-icons';
import { useTranslation } from 'react-i18next';

import useLinkedTrainSearch from 'applications/stdcm/hooks/useLinkedTrainSearch';

import type { LinkedTrainType } from '../../types';
import StdcmCard from './StdcmCard';
import StdcmDefaultCard from './StdcmDefaultCard';
import StdcmLinkedTrainResults from './StdcmLinkedTrainResults';

type StdcmLinkedTrainSearchProps = {
  disabled: boolean;
  linkedTrainType: LinkedTrainType;
  linkedOpKey: string;
};

const StdcmLinkedTrainSearch = ({
  disabled,
  linkedTrainType,
  linkedOpKey,
}: StdcmLinkedTrainSearchProps) => {
  const { t, i18n } = useTranslation('stdcm');
  const [displayLinkedTrainSearch, setShowLinkedTrainSearch] = useState(false);
  const [isLinkedTrainDateValid, setIsLinkedTrainDateValid] = useState(true);

  const {
    displaySearchButton,
    launchTrainScheduleSearch,
    linkedTrainDate,
    linkedTrainResults,
    resetLinkedTrainSearch,
    selectableSlot,
    setDisplaySearchButton,
    setLinkedTrainDate,
    setTrainNameInput,
    trainNameInput,
  } = useLinkedTrainSearch();

  const removeLinkedTrainCard = () => {
    setShowLinkedTrainSearch(false);
    resetLinkedTrainSearch();
  };

  return (
    <div
      data-testid={`${linkedTrainType}-container`}
      className={`stdcm-linked-train-search-container ${linkedTrainType}-linked-train`}
    >
      {!displayLinkedTrainSearch ? (
        <StdcmDefaultCard
          disabled={disabled}
          text={t(`linkedTrainDefaultCard.${linkedTrainType}`)}
          Icon={linkedTrainType === 'anterior' ? <ArrowUp size="lg" /> : <ArrowDown size="lg" />}
          className="add-linked-train"
          onClick={() => setShowLinkedTrainSearch(true)}
          testIdPrefix="add-linked-train"
        />
      ) : (
        <StdcmCard
          disabled={disabled}
          name={t(`trainPath.linkedTrain.${linkedTrainType}`)}
          title={
            <button
              data-testid="linked-train-delete-button"
              type="button"
              onClick={removeLinkedTrainCard}
            >
              {t('translation:common.delete').toLowerCase()}
            </button>
          }
          className="linked-train"
          testIdPrefix="linked-train"
        >
          <div className="linked-train-inputs">
            <Input
              testIdPrefix="linked-train-id"
              id="linked-train-id"
              type="text"
              value={trainNameInput}
              onChange={(e) => {
                setDisplaySearchButton(true);
                setTrainNameInput(e.target.value);
              }}
              label="N°"
              narrow
            />
            <DatePicker
              testIdPrefix="linked-train-date"
              inputProps={{
                id: 'linked-train-date',
                label: 'Date',
                name: 'op-date',
                narrow: true,
              }}
              selectableSlot={selectableSlot}
              value={linkedTrainDate}
              onDateChange={(date) => {
                setDisplaySearchButton(true);
                setIsLinkedTrainDateValid(date !== undefined);
                if (date) {
                  setLinkedTrainDate(date);
                }
              }}
              calendarPickerProps={{ locale: i18n.language }}
            />
          </div>
          {displaySearchButton && (
            <button
              data-testid="linked-train-search-button"
              className="stdcm-linked-train-button"
              type="button"
              onClick={launchTrainScheduleSearch}
              disabled={!isLinkedTrainDateValid}
            >
              {t('find')}
            </button>
          )}
          {!displaySearchButton && !linkedTrainResults && (
            <div className="stdcm-linked-train-button white">
              <Gear size="lg" className="stdcm-linked-train-loading" />
            </div>
          )}
          {linkedTrainResults &&
            (linkedTrainResults.length > 0 ? (
              <StdcmLinkedTrainResults
                linkedTrainResults={linkedTrainResults}
                linkedOp={{
                  extremityType: linkedTrainType === 'anterior' ? 'destination' : 'origin',
                  key: linkedOpKey,
                }}
              />
            ) : (
              <p className="text-center mb-0">{t('noCorrespondingResults')}</p>
            ))}
        </StdcmCard>
      )}
    </div>
  );
};

export default StdcmLinkedTrainSearch;
