import { useCallback, useState } from 'react';

import { Button, Dialog } from '@osrd-project/ui-core';
import { Blocked } from '@osrd-project/ui-icons';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';

import { LoaderFill } from 'common/Loaders';
import { getErrorMessage } from 'utils/error';

import type { TrainScheduleSetTimetable } from '../Timetable/utils';
import TrainScheduleSetCart from './TrainScheduleSetsCart';
import TrainScheduleSetCatalog from './TrainScheduleSetsCatalog';
import type { CartManagement, TrainScheduleSetImportType } from './types';
import useLoadCatalog from './useLoadCatalog';

type TrainScheduleSetCatalogDialogueProps = {
  onCancel: () => void;
  onSubmit: (
    data: Array<{ type: TrainScheduleSetImportType; trainScheduleSet: TrainScheduleSetTimetable }>
  ) => void | Promise<void>;
};

const TrainScheduleSetCatalogDialog = ({
  onCancel,
  onSubmit,
}: TrainScheduleSetCatalogDialogueProps) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'importTrainScheduleSet' });
  const { loading, error, data, trainScheduleSetsAlreadyImported } = useLoadCatalog();
  const [cart, setCart] = useState<CartManagement['cart']>([]);
  const [isSubmitting, setIsSubmitting] = useState(false);

  /**
   * Add or update a TSS to cart.
   */
  const upsertToCart: CartManagement['upsertToCart'] = useCallback(
    (trainScheduleSetId, importType) => {
      setCart((prev) => {
        const index = prev.findIndex((e) => e.trainScheduleSetId === trainScheduleSetId);
        if (index >= 0) {
          const result = [...prev];
          result[index] = { trainScheduleSetId, importType };
          return result;
        } else return [...prev, { trainScheduleSetId, importType }];
      });
    },
    [setCart]
  );

  /**
   * Remove a TSS from cart.
   */
  const removeFromCart: CartManagement['removeFromCart'] = useCallback(
    (trainScheduleSetId) =>
      setCart((prev) => prev.filter((e) => e.trainScheduleSetId !== trainScheduleSetId)),
    [setCart]
  );

  const { trainScheduleSets } = data ?? {};
  const submit = useCallback(async () => {
    // the button is disabled while importing, otherwise a double click imports twice
    setIsSubmitting(true);
    try {
      await onSubmit(
        cart.map(({ trainScheduleSetId, importType }) => {
          const trainScheduleSet = trainScheduleSets?.get(trainScheduleSetId);
          if (!trainScheduleSet)
            throw new Error(`Can't find trainSheculeSet ${trainScheduleSetId} in catalog`);
          return {
            type: importType,
            trainScheduleSet,
          };
        })
      );
      /* eslint-disable-next-line no-useless-catch -- React Compiler-based linter problems don't understand try/finally without a catch */
    } catch (e: unknown) {
      throw e;
    } finally {
      setIsSubmitting(false);
    }
  }, [cart, onSubmit, trainScheduleSets]);

  return (
    <Dialog
      fullscreen
      className={cx('import-trainscheduleset', error && 'with-error')}
      header={<h5>{t('title')}</h5>}
      footer={
        <>
          <div className="error">
            {error && (
              <>
                <Blocked variant="fill" size="lg" />
                <span>{getErrorMessage(error)}</span>
              </>
            )}
          </div>
          <div className="buttons">
            <Button
              variant="Cancel"
              label={t('cancel')}
              isDisabled={isSubmitting}
              onClick={onCancel}
            />
            <Button
              isDisabled={loading}
              isLoading={isSubmitting}
              label={t('import')}
              testIdPrefix="import-train-schedule-sets-button"
              onClick={submit}
            />
          </div>
        </>
      }
    >
      <aside className="catalog">
        {data && (
          <TrainScheduleSetCatalog
            catalog={data.catalog}
            trainScheduleSets={data.trainScheduleSets}
            disabledTrainScheduleSets={trainScheduleSetsAlreadyImported}
            cart={cart}
            upsertToCart={upsertToCart}
            removeFromCart={removeFromCart}
          />
        )}
      </aside>
      <div className="cart">
        <div className="cart-wrapper">
          {data && (
            <TrainScheduleSetCart
              catalog={data.catalog}
              trainScheduleSets={data.trainScheduleSets}
              cart={cart}
              upsertToCart={upsertToCart}
              removeFromCart={removeFromCart}
            />
          )}
        </div>
      </div>
      {loading && <LoaderFill />}
    </Dialog>
  );
};

export default TrainScheduleSetCatalogDialog;
