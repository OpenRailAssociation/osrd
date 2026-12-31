import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { Upload } from '@osrd-project/ui-icons';
import { skipToken } from '@reduxjs/toolkit/query';
import { useTranslation } from 'react-i18next';
import { Navigate } from 'react-router-dom';

import {
  osrdEditoastApi,
  type LightRollingStockWithLiveries,
  type RollingStockWithLiveries,
} from 'common/api/osrdEditoastApi';
import GrantsManager from 'common/authorization/components/GrantsManager';
import useAllowedUserRoles from 'common/authorization/hooks/useAllowedUserRoles';
import useAuthz from 'common/authorization/hooks/useAuthz';
import { useModal } from 'common/BootstrapSNCF/ModalSNCF';
import { ModalProvider } from 'common/BootstrapSNCF/ModalSNCF/ModalProvider';
import { LoaderFill } from 'common/Loaders';
import NavBar from 'common/NavBar';
import UploadFileModal from 'common/uploadFileModal';
import { SearchRollingStock } from 'modules/rollingStock/components/RollingStockSelector';
import useFilterRollingStock from 'modules/rollingStock/hooks/useFilterRollingStock';
import { setFailure, setSuccess } from 'reducers/main';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';
import { getAsyncMemoData, useRefreshableAsyncMemo } from 'utils/useAsyncMemo';

import {
  RollingStockEditorForm,
  RollingStockEditorFormModal,
  RollingStockInformationPanel,
} from './components';
import { RollingStockEditorList } from './components/RollingStockEditorList';

export type PageMode =
  | { type: 'idle' }
  | { type: 'create' }
  | { type: 'view'; rollingStockId: number }
  | { type: 'edit'; rollingStockId: number };

const RollingStockEditor = () => {
  const { t } = useTranslation();
  const ref2scroll = useRef<HTMLInputElement>(null);
  const { openModal, closeModal } = useModal();
  const dispatch = useAppDispatch();
  const [pageMode, setPageMode] = useState<PageMode>({ type: 'idle' });
  const selectedRollingStockId = useMemo(() => {
    if (pageMode.type === 'view' || pageMode.type === 'edit') return pageMode.rollingStockId;
    return undefined;
  }, [pageMode]);

  const { checkUserRole } = useAuthz();
  const hasOperationalStudiesRole = checkUserRole(['OperationalStudies']);

  const [postRollingstock] = osrdEditoastApi.endpoints.postRollingStock.useMutation();

  const {
    filteredRollingStockList,
    filters,
    searchRollingStock,
    toggleFilter,
    selectCategoryFilter,
    isLoading,
    resetFilters,
  } = useFilterRollingStock();

  const { getUserPrivileges } = useAuthz();

  const { refresh: userPrivilegesrefresh, data: selectedRollingStockPrivilegesState } =
    useRefreshableAsyncMemo(
      async (controller) => {
        if (selectedRollingStockId === undefined) return undefined;
        const data = await getUserPrivileges(
          { rolling_stock: [selectedRollingStockId] },
          { signal: controller.signal }
        );
        return {
          id: selectedRollingStockId,
          privileges: data.rolling_stock?.[selectedRollingStockId],
        };
      },
      [getUserPrivileges, selectedRollingStockId]
    );

  // Guard against the id/privileges pair from a previous selection still being 'ready'
  // in the render right after selectedRollingStockId changes (state resets in an effect,
  // which runs after that render), which would apply another rolling stock's privileges.
  const readyPrivileges = getAsyncMemoData(selectedRollingStockPrivilegesState);
  const selectedRollingStockPrivileges =
    readyPrivileges !== undefined && readyPrivileges.id === selectedRollingStockId
      ? readyPrivileges.privileges
      : undefined;

  const canRead =
    selectedRollingStockId !== undefined && selectedRollingStockPrivileges?.has('can_read');

  const fullQuery = osrdEditoastApi.endpoints.getRollingStockByRollingStockId.useQuery(
    canRead ? { rollingStockId: selectedRollingStockId } : skipToken
  );

  const restrictedQuery = osrdEditoastApi.endpoints.getLightRollingStockByRollingStockId.useQuery(
    selectedRollingStockId !== undefined && !canRead
      ? { rollingStockId: selectedRollingStockId }
      : skipToken
  );

  const { data: selectedRollingStock, isFetching: isSelectedRollingStockLoading } = canRead
    ? fullQuery
    : restrictedQuery;

  // depending on the current key of ref2scroll, scroll to the selected rolling stock card when it is opened with scrollIntoView()
  // scrollBy() is used to ensure that the card will be found even if the list is too long
  useEffect(() => {
    if (selectedRollingStockId !== undefined) {
      setTimeout(() => {
        ref2scroll.current?.scrollIntoView({
          behavior: 'smooth',
        });
        window.scrollBy(0, -500);
      }, 1000);
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [ref2scroll.current, isLoading]);

  const importFile = useCallback(
    async (file: File) => {
      closeModal();
      const failure = (error: unknown) => {
        dispatch(
          setFailure(
            castErrorToFailure(error, {
              name: t('rollingStock.messages.failure'),
            })
          )
        );
      };
      try {
        const fileContent = await file.text();
        const data = JSON.parse(fileContent);
        postRollingstock({
          locked: false,
          rollingStockForm: data,
        })
          .unwrap()
          .then((res) => {
            setPageMode({ type: 'view', rollingStockId: res.id });
            dispatch(
              setSuccess({
                title: t('rollingStock.messages.success'),
                text: t('rollingStock.messages.rollingStockAdded'),
              })
            );
          })
          .catch((error) => {
            console.error('Error posting rolling stock:', error);
            failure(error);
          });
      } catch (error) {
        console.error('Error reading file:', error);
        failure(error);
      }
    },
    [postRollingstock, closeModal, dispatch, t]
  );

  const openUploadFileModal = useCallback(() => {
    openModal({ content: <UploadFileModal handleSubmit={importFile} /> });
  }, [openModal, importFile]);

  const openRollingStockEditorFormModal = useCallback(() => {
    openModal({
      content: (
        <RollingStockEditorFormModal
          mainText={t('common.leaveEditionMode')}
          onSubmit={() =>
            setPageMode((prev) =>
              prev.type === 'edit' ? { ...prev, type: 'view' } : { type: 'idle' }
            )
          }
          buttonText={t('common.confirm')}
        />
      ),
    });
  }, [openModal, setPageMode, t]);

  const asFullRollingStock = (
    rollingStock: LightRollingStockWithLiveries | RollingStockWithLiveries
  ) => {
    if (!('inertia_coefficient' in rollingStock)) {
      throw new Error('Expected a full rolling stock');
    }
    return rollingStock;
  };

  const { rollingStockEditorAllowed } = useAllowedUserRoles();
  if (!rollingStockEditorAllowed) return <Navigate to="/403" replace />;

  return (
    <>
      <NavBar appName={<>{t('applications.rolling-stocks-editor')}</>} />
      <div className="d-flex rollingstock-editor">
        {/*  Aside */}
        <div className="rollingstock-editor-left-container">
          {/* Overlay to disable the list while editing */}
          {(pageMode.type === 'create' || pageMode.type === 'edit') && (
            <div
              className="rollingstock-editor-disablelist"
              role="button"
              tabIndex={0}
              onClick={openRollingStockEditorFormModal}
            >
              <span>{t('rollingStock.listDisabled')}</span>
            </div>
          )}

          {hasOperationalStudiesRole && (
            <div className="d-flex items-center mb-4 w-100 rollingstock-editor-actions">
              <button
                type="button"
                className="btn btn-primary"
                data-testid="new-rollingstock-button"
                onClick={() => setPageMode({ type: 'create' })}
              >
                {t('rollingStock.addNewRollingStock')}
              </button>
              <button
                type="button"
                className="d-flex justify-content-start mb-2 py-1 px-2"
                data-testid="import-rollingstock-button"
                aria-label={t('rollingStock.importRollingStock')}
                title={t('rollingStock.importRollingStock')}
                onClick={openUploadFileModal}
              >
                <Upload className="mr-2" />
                {t('rollingStock.importRollingStock')}
              </button>
            </div>
          )}

          <SearchRollingStock
            filteredRollingStockList={filteredRollingStockList}
            filters={filters}
            searchRollingStock={searchRollingStock}
            toggleFilter={toggleFilter}
            selectCategoryFilter={selectCategoryFilter}
            hasWhiteBackground
          />

          <RollingStockEditorList
            isLoading={isLoading}
            pageMode={pageMode}
            setPageMode={setPageMode}
            resetFilters={resetFilters}
            data={filteredRollingStockList}
            selectedRollingStock={selectedRollingStock}
            selectedRollingStockPrivileges={selectedRollingStockPrivileges}
            ref2scroll={ref2scroll}
          />
        </div>

        {/* Main  */}
        <div className="rollingstock-editor-main-container">
          {/* Create */}
          {pageMode.type === 'create' && <RollingStockEditorForm setPageMode={setPageMode} />}
          {/* Edit */}
          {pageMode.type === 'edit' && (
            <>
              {selectedRollingStock && canRead && (
                <RollingStockEditorForm
                  rollingStockData={asFullRollingStock(selectedRollingStock)}
                  setPageMode={setPageMode}
                />
              )}
              {isSelectedRollingStockLoading && <LoaderFill />}
            </>
          )}
          {/* View */}
          {pageMode.type === 'view' && (
            <>
              {isSelectedRollingStockLoading && <LoaderFill />}
              {selectedRollingStock && (
                <div className={'rollingstock-editor-form'}>
                  <RollingStockInformationPanel rollingStock={selectedRollingStock} />
                  <GrantsManager
                    resourceId={selectedRollingStock.id}
                    resourceType="rolling_stock"
                    userPrivileges={selectedRollingStockPrivileges}
                    onChangeSuccess={userPrivilegesrefresh}
                  />
                </div>
              )}
            </>
          )}
          {/* Empty placeholder */}
          {pageMode.type === 'idle' && (
            <p className="rollingstock-editor-unselected">{t('rollingStock.chooseRollingStock')}</p>
          )}
        </div>
      </div>
    </>
  );
};

const RollingStockEditorWrapper = () => (
  <ModalProvider>
    <RollingStockEditor />
  </ModalProvider>
);

export default RollingStockEditorWrapper;
