import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import useCheckUserRole from '../../../common/authorization/hooks/useCheckUserRole';
import { REQUIRED_USER_ROLES_FOR } from '../../../common/authorization/roleBaseAccessControl';
import { useModal } from '../../../common/BootstrapSNCF/ModalSNCF';

type AddNewCardProps = {
  testIdPrefix: string;
  className: string;
  modalComponent?: ReactNode;
  item: 'project' | 'study' | 'scenario';
  onOpenModal?: () => void;
};

const AddNewCard = ({
  testIdPrefix,
  className,
  modalComponent,
  item,
  onOpenModal,
}: AddNewCardProps) => {
  const { t } = useTranslation('operational-studies');
  const { openModal } = useModal();

  const newProjectStudyScenarioAllowed = useCheckUserRole(
    REQUIRED_USER_ROLES_FOR.FEATURES.CREATE_NEW_PROJECT_STUDY_SCENARIO
  );

  return (
    <div
      data-testid={testIdPrefix}
      className={className}
      {...(!newProjectStudyScenarioAllowed && { 'aria-disabled': true })}
      role="button"
      tabIndex={0}
      onClick={() => {
        if (!newProjectStudyScenarioAllowed) return;
        if (modalComponent) {
          openModal({ content: modalComponent, size: 'xl', className: 'no-close-modal' });
        } else {
          onOpenModal?.();
        }
      }}
    >
      <div className="legend">{t(`${item}.create`)}</div>
    </div>
  );
};

export default AddNewCard;
