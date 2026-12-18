import { useRef, useState } from 'react';

import { Button, Dialog } from '@osrd-project/ui-core';
import { useTranslation } from 'react-i18next';
import { v4 as uuidv4 } from 'uuid';

import {
  osrdEditoastApi,
  type GetAuthzUsersApiResponse,
  type Role,
} from 'common/api/osrdEditoastApi';
import useAuthz from 'common/authorization/hooks/useAuthz';
import { setFailure, setSuccess } from 'reducers/main';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';
import useModalFocusTrap from 'utils/hooks/useModalFocusTrap';

import UserEditForm, { type UserEditFormState, UserEditFormMode } from './UserEditForm';

import './styles/user-list-table.css';

const ROLE_ORDER: Record<Role, number> = {
  Admin: 0,
  Stdcm: 1,
  OperationalStudies: 2,
  DebugStdcm: 3,
};

function DeleteUserDialog({
  userName,
  onClose,
  onDelete,
  isDeleting,
}: {
  userName: string;
  onClose: () => void;
  onDelete: () => void;
  isDeleting: boolean;
}) {
  const { t } = useTranslation('admin-dashboard');
  const title = t('deleteConfirmation.title');
  const buttonsRef = useRef<HTMLDivElement>(null);
  useModalFocusTrap(buttonsRef, onClose, { focusOnFirstElement: true });

  return (
    <Dialog
      className="delete-user-dialog"
      aria-modal="true"
      aria-labelledby="delete-user-dialog-title"
      header={<h5 id="delete-user-dialog-title">{title}</h5>}
      footer={
        <div className="buttons" ref={buttonsRef}>
          <Button
            variant="Cancel"
            label={t('userForm.cancel')}
            onClick={onClose}
            isDisabled={isDeleting}
          />
          <Button
            variant="Destructive"
            label={t('userForm.deleteUser')}
            onClick={onDelete}
            isLoading={isDeleting}
          />
        </div>
      }
    >
      {t('deleteConfirmation.message', { name: userName })}
    </Dialog>
  );
}

function RoleTag({ userRole }: { userRole: Role }) {
  'use memo';
  const { t } = useTranslation('admin-dashboard');
  const text = t(`roles.${userRole}`, { defaultValue: 'unknown' });
  return (
    <li className="role-tag" data-role={userRole}>
      {text}
    </li>
  );
}

function Row({
  name,
  identities,
  groups,
  effective_roles,
  inert,
  onClick,
}: GetAuthzUsersApiResponse[number] & {
  inert: boolean;
  onClick: () => void;
}) {
  'use memo';
  const sortedRoles = effective_roles.toSorted((a, b) => ROLE_ORDER[a] - ROLE_ORDER[b]);
  return (
    <tr className="user-row" inert={inert} onClick={onClick}>
      <td>{name}</td>
      <td>
        <ul className="identities-list">
          {identities.map((identity) => (
            <li key={identity}>{identity}</li>
          ))}
        </ul>
      </td>
      <td className="groups-list">
        <ul>
          {groups.map(({ id, name: groupName }) => (
            <li key={id}>{groupName}</li>
          ))}
        </ul>
      </td>
      <td>
        <ul className="roles-list">
          {sortedRoles.map((role) => (
            <RoleTag key={role} userRole={role} />
          ))}
        </ul>
      </td>
    </tr>
  );
}

export function UserListTable() {
  'use memo';

  const { t } = useTranslation('admin-dashboard');
  const dispatch = useAppDispatch();
  const [createUser, { isLoading: isCreating }] =
    osrdEditoastApi.endpoints.postAuthzUsers.useMutation();
  const [updateUser, { isLoading: isUpdating }] =
    osrdEditoastApi.endpoints.patchAuthzUsersByUserId.useMutation();
  const [deleteUser, { isLoading: isDeleting }] =
    osrdEditoastApi.endpoints.deleteAuthzUsersByUserId.useMutation();
  const [editionState, setEditionState] = useState<{
    userId: number | null;
    initialFormState: UserEditFormState;
  } | null>(null);
  const [isDeleteDialogOpen, setIsDeleteDialogOpen] = useState(false);
  const isFormOpen = editionState !== null;
  const { data: users } = osrdEditoastApi.endpoints.getAuthzUsers.useQuery();
  const sortedUsers = users?.toSorted((a, b) => b.id - a.id);
  const { userId: currentUserId } = useAuthz();

  const handleDeleteUser = async (userId: number) => {
    try {
      await deleteUser({ userId }).unwrap();
      dispatch(
        setSuccess({
          title: t('userDeleted'),
          text: t('userDeletedMessage'),
        })
      );
      setIsDeleteDialogOpen(false);
      setEditionState(null);
    } catch (error) {
      dispatch(setFailure(castErrorToFailure(error)));
    }
  };

  const saveUser = async (
    userId: number | null,
    { name, groups, roles, identities }: UserEditFormState
  ) => {
    const body = {
      name,
      groups,
      roles,
      identities: identities.map(({ provider, identifier }) => `${provider}/${identifier}`),
    };
    try {
      if (userId !== null) {
        await updateUser({ userId, body }).unwrap();
        dispatch(
          setSuccess({
            title: t('userUpdated'),
            text: t('userUpdatedMessage', { name }),
          })
        );
      } else {
        await createUser({ body }).unwrap();
        dispatch(
          setSuccess({
            title: t('userCreated'),
            text: t('userCreatedMessage', { name }),
          })
        );
      }
      setEditionState(null);
    } catch (error) {
      dispatch(setFailure(castErrorToFailure(error)));
    }
  };

  return (
    <>
      <table className="user-list-table">
        <caption>
          <div className="user-list-header">
            <p className="user-count">{t('users', { count: users?.length ?? 0 })}</p>
            {!isFormOpen && (
              <Button
                label={t('addUser')}
                size="small"
                variant="Quiet"
                onClick={() => {
                  setEditionState({
                    userId: null,
                    initialFormState: {
                      mode: UserEditFormMode.Add,
                      name: '',
                      identities: [{ key: uuidv4(), provider: '', identifier: '' }],
                      roles: [],
                      groups: [],
                    },
                  });
                }}
              />
            )}
          </div>
        </caption>
        <tbody>
          {isFormOpen && (
            <UserEditForm
              initialState={editionState.initialFormState}
              canDelete={editionState.userId !== currentUserId}
              onSubmit={(form) => saveUser(editionState.userId, form)}
              onDelete={() => setIsDeleteDialogOpen(true)}
              isLoading={isCreating || isUpdating}
              onCancel={() => setEditionState(null)}
            />
          )}
          {sortedUsers?.map((user) => (
            <Row
              key={user.id}
              {...user}
              inert={isFormOpen}
              onClick={() => {
                setEditionState({
                  userId: user.id,
                  initialFormState: {
                    mode: UserEditFormMode.Edit,
                    name: user.name,
                    identities: user.identities.map((identity) => ({
                      key: uuidv4(),
                      provider: identity.split('/', 2)[0],
                      // NOTE: identifiers theoretically can contain slashes
                      identifier: identity.split('/').slice(1).join('/'),
                    })),
                    roles: user.direct_roles,
                    groups: user.groups.map(({ id }) => id),
                  },
                });
              }}
            />
          ))}
        </tbody>
      </table>
      {isDeleteDialogOpen && (
        <DeleteUserDialog
          userName={editionState!.initialFormState.name}
          onClose={() => {
            if (!isDeleting) setIsDeleteDialogOpen(false);
          }}
          onDelete={() => handleDeleteUser(editionState!.userId!)}
          isDeleting={isDeleting}
        />
      )}
    </>
  );
}
