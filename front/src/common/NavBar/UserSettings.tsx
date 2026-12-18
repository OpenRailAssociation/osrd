import { useCallback, useContext, useEffect, useState } from 'react';

import { ComboBox, Switch, useDefaultComboBox } from '@osrd-project/ui-core';
import { Gear, ShieldCheck } from '@osrd-project/ui-icons';
import { skipToken } from '@reduxjs/toolkit/query';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import { osrdEditoastApi, type SearchResultItemUser } from 'common/api/osrdEditoastApi';
import useAuthz from 'common/authorization/hooks/useAuthz';
import InputSNCF from 'common/BootstrapSNCF/InputSNCF';
import { ModalBodySNCF, ModalHeaderSNCF } from 'common/BootstrapSNCF/ModalSNCF';
import { ModalContext } from 'common/BootstrapSNCF/ModalSNCF/ModalProvider';
import { setFailure } from 'reducers/main';
import { FEATURE_FLAGS, updateFeatureFlags, updateSafeWord } from 'reducers/user';
import { getUserPreferences } from 'reducers/user/userSelectors';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';
import useAuth from 'utils/hooks/useAuth';
import { useDebounce } from 'utils/hooks/useDebounce';

const UserSettings = () => {
  const [userSearchQuery, setUserSearchQuery] = useState('');
  const userPreferences = useSelector(getUserPreferences);
  const [safeWordText, setSafeWordText] = useState(userPreferences.safeWord);
  const dispatch = useAppDispatch();
  const { closeModal } = useContext(ModalContext);
  const { isSuperUser } = useAuthz();
  const { impersonatedUser, impersonate } = useAuth();

  const debouncedUserSearchQuery = useDebounce(userSearchQuery, 500);
  const debouncedSafeWord = useDebounce(safeWordText, 500);

  const { data: rawUserList = [], error } = osrdEditoastApi.endpoints.postSearch.useQuery(
    isSuperUser && !impersonatedUser
      ? {
          // todo: find a way to communicate to the user that search results can go over this limit
          // infinite scroll would also be a solution
          // not prioizing exact matches could also be an issue (for example for a user with a short name)
          pageSize: 25,
          searchPayload: {
            object: 'user',
            query: ['search', ['name'], debouncedUserSearchQuery],
          },
        }
      : skipToken
  );
  const userList = rawUserList as SearchResultItemUser[];

  useEffect(() => {
    if (error) {
      dispatch(setFailure(castErrorToFailure(error)));
    }
  }, [error, dispatch]);

  const getSubjectName = useCallback((subject: SearchResultItemUser) => subject.name, []);
  const userComboBoxDefaultProps = useDefaultComboBox(userList, getSubjectName);

  const handleSubjectSelection = useCallback(
    (subject: SearchResultItemUser | undefined) => {
      if (subject) {
        void impersonate(subject);
        closeModal();
      }
    },
    [impersonate, closeModal]
  );

  useEffect(() => {
    dispatch(updateSafeWord(debouncedSafeWord));
  }, [debouncedSafeWord, dispatch]);

  const { t } = useTranslation(['translation', 'operational-studies']);
  return (
    <>
      <ModalHeaderSNCF withCloseButton>
        <h1 className="d-flex align-items-center">
          <Gear variant="fill" size="lg" />
          <span className="ml-2">{t('nav-bar.userSettings')}</span>
        </h1>
      </ModalHeaderSNCF>
      <ModalBodySNCF>
        <InputSNCF
          id="safe-word-input"
          label={t('nav-bar.safeWord')}
          clearButton
          onClear={() => {
            dispatch(updateSafeWord(''));
            setSafeWordText('');
          }}
          placeholder={t('nav-bar.yourSafeWord')}
          onChange={(e) => setSafeWordText(e.target.value)}
          value={safeWordText}
          type="text"
          noMargin
          unit={
            <span className={cx('lead', safeWordText !== '' && 'text-success')}>
              <ShieldCheck />
            </span>
          }
        />
        <small className="form-text text-muted">{t('nav-bar.safeWordHelp')}</small>
        {FEATURE_FLAGS.map((flag) => (
          <div className="my-4" key={flag}>
            <Switch
              id={`feature-flag-${flag}`}
              label={t(`nav-bar.featureFlags.${flag}`)}
              checked={userPreferences.featureFlags[flag] ?? false}
              onChange={(event) =>
                dispatch(
                  updateFeatureFlags({
                    ...userPreferences.featureFlags,
                    [flag]: event.target.checked,
                  })
                )
              }
            />
          </div>
        ))}
        {isSuperUser && !impersonatedUser && (
          <>
            <div className="font-weight-medium mb-2 mt-2">{t('nav-bar.impersonation')}</div>
            <ComboBox
              id="impersonation"
              testIdPrefix="impersonation"
              value={impersonatedUser}
              getSuggestionLabel={(subject) => subject.name}
              onSelectSuggestion={handleSubjectSelection}
              {...userComboBoxDefaultProps}
              autoComplete="off"
              narrow
              onChange={setUserSearchQuery}
            />
          </>
        )}
      </ModalBodySNCF>
    </>
  );
};

export default UserSettings;
