import { useState } from 'react';

import { Lock, Trash } from '@osrd-project/ui-icons';
import { useTranslation } from 'react-i18next';

import type { Infra } from 'common/api/osrdEditoastApi';
import ProtectedButton from 'common/authorization/components/ProtectedButton';
import type { Privilege } from 'common/authorization/types';
import InputSNCF from 'common/BootstrapSNCF/InputSNCF';

import ActionsBar from './InfraSelectorEditionActionsBar';
import InfraSelectorEditionActionsBarDelete from './InfraSelectorEditionActionsBarDelete';
import { editoastUpToDateIndicator } from './InfraSelectorModalBodyStandard';

const EMPTY_USER_PRIVILEGES = new Set<Privilege>();

type InfraSelectorEditionItemProps = {
  infra: Infra;
  isFocused?: number;
  setIsFocused: (infraId?: number) => void;
  userPrivileges?: Set<Privilege>;
};

const InfraSelectorEditionItem = ({
  infra,
  isFocused,
  setIsFocused,
  userPrivileges = EMPTY_USER_PRIVILEGES,
}: InfraSelectorEditionItemProps) => {
  const [value, setValue] = useState(infra.name);
  const [runningDelete, setRunningDelete] = useState(false);
  const { t } = useTranslation();

  return (
    <div className="infraslist-item-edition" data-testid={`infra-edition-item-${infra.name}`}>
      {runningDelete ? (
        <InfraSelectorEditionActionsBarDelete setRunningDelete={setRunningDelete} infra={infra} />
      ) : (
        <>
          {isFocused !== infra.id && (
            <ProtectedButton
              className="infraslist-item-action delete"
              data-testid="infra-delete-button"
              title={t('infraManagement.actions.delete')}
              onClick={() => setRunningDelete(true)}
              userPrivileges={userPrivileges}
              requiredPrivileges={['can_delete']}
            >
              <Trash />
            </ProtectedButton>
          )}
          <div className="infraslist-item-edition-block">
            <div className="infraslist-item-edition-main">
              {isFocused === infra.id ? (
                <span className="w-100 py-1">
                  <InputSNCF
                    id={`name-infra-${infra.id}`}
                    type="text"
                    sm
                    onChange={(e) => setValue(e.target.value)}
                    value={value}
                    focus
                    selectAllOnFocus
                    noMargin
                  />
                </span>
              ) : (
                <>
                  <span className="flex-grow-1 infra-name" data-testid="infra-edition-item-name">
                    {infra.name}
                  </span>
                  {infra.locked && (
                    <span className="infra-lock" data-testid="infra-locked-badge">
                      <small>{t('infraManagement.locked')}</small>
                      <Lock />
                    </span>
                  )}
                </>
              )}
            </div>
            <div className="infraslist-item-edition-footer">
              <span>ID {infra.id}</span>
              <span>RAILJSON V{infra.railjson_version}</span>
              <span>
                V{infra.version}
                {editoastUpToDateIndicator(infra.version, infra.generated_version)}
              </span>
            </div>
          </div>
          <div className="infraslist-item-actionsbar">
            <ActionsBar
              infra={infra}
              isFocused={isFocused}
              setIsFocused={setIsFocused}
              inputValue={value}
              userPrivileges={userPrivileges}
            />
          </div>
        </>
      )}
    </div>
  );
};

export default InfraSelectorEditionItem;
