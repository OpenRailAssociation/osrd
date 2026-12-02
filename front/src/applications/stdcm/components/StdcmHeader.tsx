import { useState } from 'react';

import { Bug, SignOut } from '@osrd-project/ui-icons';
import { skipToken } from '@reduxjs/toolkit/query';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import { osrdRailwayManagerApi } from 'common/api/osrdRailwayManagerApi';
import useAuthz from 'common/authorization/hooks/useAuthz';
import { getRailwayManagerInterfaceUrl } from 'reducers/main/mainSelector';
import useAuth from 'utils/hooks/useAuth';
import useDeploymentSettings from 'utils/hooks/useDeploymentSettings';

import StdcmRequestsSentModal from './StdcmRequestsSent/StdcmRequestsSentModal';

const LogoSTDCM = () => {
  const deploymentSettings = useDeploymentSettings();

  if (deploymentSettings) {
    return deploymentSettings.stdcmLogo ? (
      <img src={deploymentSettings.stdcmLogo} alt="STDCM Logo" className="stdcm-header__logo" />
    ) : (
      <span className="stdcm-header__title pl-5">STDCM</span>
    );
  }
  return null;
};

type StdcmHeaderProps = {
  isDebugMode: boolean;
  onDebugModeToggle: () => void;
  toggleHelpModule: () => void;
  showHelpModule: boolean;
};

const StdcmHeader = ({
  isDebugMode,
  onDebugModeToggle,
  toggleHelpModule,
  showHelpModule,
}: StdcmHeaderProps) => {
  const { t } = useTranslation(['stdcm', 'translation']);
  const { isSuperUser, userRoles } = useAuthz();
  const { impersonatedUser, impersonate } = useAuth();
  const railwayManagerUrl = useSelector(getRailwayManagerInterfaceUrl);
  const [showRequestsSentModal, setShowRequestsSentModal] = useState(false);

  const { data: sendLMRAuthorizedResponse } =
    osrdRailwayManagerApi.endpoints.getSendLastMinuteRequestAuthorized.useQuery(
      railwayManagerUrl ? undefined : skipToken
    );

  return (
    <div className={cx('stdcm-header', impersonatedUser ? 'stdcm-header__impersonated' : 'd-flex')}>
      <LogoSTDCM />
      <div className="flex-grow-1 d-flex justify-content-center" />
      <div className="stdcm-header__debug">
        {(isSuperUser || userRoles.includes('DebugStdcm')) && (
          <button
            data-testid="stdcm-debug-button"
            type="button"
            aria-label="stdcm-debug"
            className={cx('debug', { selected: isDebugMode, 'impersonated-bg': impersonatedUser })}
            onClick={() => onDebugModeToggle()}
          >
            <Bug />
          </button>
        )}
        {railwayManagerUrl && sendLMRAuthorizedResponse?.authorized && (
          <button
            data-testid="stdcm-requests-folder-button"
            type="button"
            aria-label={t('header.requests')}
            className={cx('ml-4 px-3', {
              'impersonated-bg': impersonatedUser,
            })}
            onClick={() => setShowRequestsSentModal(true)}
          >
            {t('header.requests')}
          </button>
        )}
        <button
          data-testid="stdcm-help-button"
          type="button"
          aria-label="stdcm-help"
          className={cx('ml-4 px-3', {
            selected: showHelpModule,
            'impersonated-bg': impersonatedUser,
          })}
          onClick={() => toggleHelpModule()}
        >
          {t('translation:common.help')}
        </button>
        {impersonatedUser && (
          <button
            type="button"
            aria-label="stdcm-impersonated"
            data-testid="stop-impersonation-btn"
            className="impersonated ml-4"
            onClick={() => impersonate(undefined)}
          >
            <SignOut />
          </button>
        )}
      </div>
      {showRequestsSentModal && (
        <StdcmRequestsSentModal onClose={() => setShowRequestsSentModal(false)} />
      )}
    </div>
  );
};

export default StdcmHeader;
