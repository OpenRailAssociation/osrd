import Countdown from 'react-countdown';
import { useTranslation } from 'react-i18next';

import { type Infra, osrdEditoastApi } from 'common/api/osrdEditoastApi';
import { Spinner } from 'common/Loaders';
import { useInfraActions, useInfraID } from 'common/osrdContext';
import { setFailure, setSuccess } from 'reducers/main';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';

type InfraSelectorEditionActionsBarDeleteProps = {
  infra: Infra;
  setRunningDelete: (runningDelete: boolean) => void;
};

const InfraSelectorEditionActionsBarDelete = ({
  infra,
  setRunningDelete,
}: InfraSelectorEditionActionsBarDeleteProps) => {
  const { t } = useTranslation();
  const dispatch = useAppDispatch();
  const currentInfraID = useInfraID();
  const { updateInfraID } = useInfraActions();

  const [deleteInfra, { isLoading: isDeleting }] =
    osrdEditoastApi.endpoints.deleteInfraByInfraId.useMutation();

  async function handleDeleteInfra() {
    try {
      await deleteInfra({ infraId: infra.id }).unwrap();
      setRunningDelete(false);
      dispatch(
        setSuccess({
          title: t('infraManagement.infraDeleted', { name: infra.name }),
          text: '',
        })
      );
      if (infra.id === currentInfraID) {
        dispatch(updateInfraID(undefined));
      }
    } catch (e) {
      dispatch(setFailure(castErrorToFailure(e)));
    }
  }

  const countDownDelete = ({ seconds, completed }: { seconds: number; completed: boolean }) => {
    if (completed) {
      return (
        <button
          type="button"
          className="infraslist-item-edition-delete-buttons yes"
          data-testid="infra-delete-confirm-button"
          onClick={handleDeleteInfra}
        >
          {t('infraManagement.yes')}
        </button>
      );
    }
    return (
      <button type="button" className="infraslist-item-edition-delete-buttons almost-yes">
        {seconds}s
      </button>
    );
  };

  return (
    <div className="infraslist-item-edition-delete">
      <div className="infraslist-item-edition-delete-main">
        <div>
          <div className="small">{t('infraManagement.deleteConfirm')}</div>
          <div className="font-weight-bold">{infra.name}</div>
        </div>
      </div>
      <div className="infraslist-item-delete-button-container">
        {isDeleting ? (
          <Spinner />
        ) : (
          <>
            <button
              type="button"
              className="infraslist-item-edition-delete-buttons no"
              onClick={() => {
                setRunningDelete(false);
              }}
            >
              {t('infraManagement.no')}
            </button>
            {/* TODO: fix this lint */}
            {/* eslint-disable-next-line react/purity */}
            <Countdown date={Date.now() + 3000} renderer={countDownDelete} />
          </>
        )}
      </div>
    </div>
  );
};

export default InfraSelectorEditionActionsBarDelete;
