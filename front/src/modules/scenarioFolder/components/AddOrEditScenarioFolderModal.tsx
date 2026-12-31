import { useState } from 'react';

import { Button, Dialog, Input, TokenInput } from '@osrd-project/ui-core';
import { noop } from 'lodash';
import { useTranslation } from 'react-i18next';

import PictureUploader from 'applications/operationalStudies/components/Project/PictureUploader';
import { isInvalidName } from 'applications/operationalStudies/utils';
import { postDocument } from 'common/api/documentApi';
import { osrdEditoastApi, type ScenarioFolder } from 'common/api/osrdEditoastApi';
import { setFailure } from 'reducers/main';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';

type AddOrEditScenarioFolderModalProps = {
  // Only given when editing a scenario folder
  folder?: ScenarioFolder;
  // Scenario folder in which the new scenario folder is created, the root if not given
  parentId?: number;
  fieldToFocus?: 'name' | 'tags';
  onCancel: () => void;
};

const AddOrEditScenarioFolderModal = ({
  folder,
  parentId,
  fieldToFocus = 'name',
  onCancel,
}: AddOrEditScenarioFolderModalProps) => {
  'use memo';

  const { t } = useTranslation(['operational-studies', 'translation']);
  const dispatch = useAppDispatch();
  const [postFolder] = osrdEditoastApi.endpoints.postScenarioFolders.useMutation();
  const [patchFolder] = osrdEditoastApi.endpoints.patchScenarioFoldersByFolderId.useMutation();

  const [name, setName] = useState(folder?.name ?? '');
  const [tags, setTags] = useState(folder?.tags ?? []);
  // undefined: image unchanged, null: image removed
  const [newImage, setNewImage] = useState<Blob | null>();
  const [displayError, setDisplayError] = useState(false);
  const [isLoading, setIsLoading] = useState(false);

  const isNameInvalid = isInvalidName(name.trim());
  const currentImageId = newImage === null ? null : folder?.image_id;

  const uploadImage = async (image: Blob) => {
    const imageId = await postDocument(image);
    if (!imageId) throw new Error(t('project.error.unableToPostDocumentTitle'));
    return imageId;
  };

  const handleSubmit = async (e: React.SubmitEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (isLoading) return;
    if (isNameInvalid) {
      setDisplayError(true);
      return;
    }
    setIsLoading(true);
    try {
      const imageId = newImage ? await uploadImage(newImage) : currentImageId;
      const folderForm = { name: name.trim(), tags, image_id: imageId };
      if (folder) {
        await patchFolder({ folderId: folder.id, scenarioFolderPatchForm: folderForm }).unwrap();
      } else {
        await postFolder({
          scenarioFolderCreateForm: { ...folderForm, parent_id: parentId },
        }).unwrap();
      }
      onCancel();
    } catch (error) {
      dispatch(setFailure(castErrorToFailure(error)));
      setIsLoading(false);
    }
  };

  return (
    <Dialog
      data-testid="folder-modal"
      className="add-or-edit-scenario-folder-modal"
      bodyClassname="add-or-edit-scenario-folder-body"
      header={<h1>{t('scenarioFolder.identification')}</h1>}
      footer={
        <>
          <Button
            variant="Normal"
            type="button"
            size="medium"
            label={t('translation:common.cancel')}
            testIdPrefix="cancel-folder"
            isDisabled={isLoading}
            onClick={onCancel}
          />
          <Button
            type="submit"
            size="medium"
            form="add-or-edit-scenario-folder-form"
            label={t('translation:common.save')}
            testIdPrefix="save-folder"
            isLoading={isLoading}
            onClick={noop}
          />
        </>
      }
    >
      <form
        id="add-or-edit-scenario-folder-form"
        className="add-or-edit-scenario-folder-form"
        onSubmit={handleSubmit}
      >
        <div>
          <Input
            id="folderName"
            type="text"
            name="folderName"
            label={t('scenarioFolder.name')}
            testIdPrefix="folder-name"
            /* eslint-disable-next-line jsx-a11y/no-autofocus */
            autoFocus={fieldToFocus === 'name'}
            value={name}
            onChange={(e) => setName(e.target.value)}
            statusWithMessage={
              displayError && isNameInvalid
                ? { message: t('scenarioFolder.nameInvalid'), status: 'error' }
                : undefined
            }
          />
          <TokenInput
            className="ui-feedback"
            label={t('scenarioFolder.labels')}
            tokens={tags}
            onChange={setTags}
            testIdPrefix="folder-labels"
            /* eslint-disable-next-line jsx-a11y/no-autofocus */
            autoFocus={fieldToFocus === 'tags'}
          />
        </div>
        <PictureUploader
          image={currentImageId}
          tempProjectImage={newImage}
          setTempProjectImage={setNewImage}
        />
      </form>
    </Dialog>
  );
};

export default AddOrEditScenarioFolderModal;
