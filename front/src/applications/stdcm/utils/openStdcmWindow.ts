import type { OsrdStdcmConfState } from 'reducers/osrdconf/types';

/**
 * Open STDCM in a new tab. If a conf is given, the form is pre-filled with it
 * (without its simulations).
 */
const openStdcmWindow = (stdcmConf?: OsrdStdcmConfState) => {
  const newWindow = window.open(window.location.href, '_blank');
  if (!newWindow) return;

  if (stdcmConf) {
    newWindow.osrdStdcmConfState = {
      ...stdcmConf,
      simulations: [],
      selectedSimulationIndex: undefined,
      retainedSimulationIndex: undefined,
    };
  }
  newWindow.onload = () => {
    newWindow.focus();
  };
};

export default openStdcmWindow;
