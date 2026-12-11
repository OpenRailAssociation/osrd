import { baseEditoastApi as api } from "./baseGeneratedApis";
export const addTagTypes = [
  "assets",
  "authz",
  "catalog_entry",
  "documents",
  "electrical_profiles",
  "infra",
  "rolling_stock",
  "delimited_area",
  "pathfinding",
  "routes",
  "layers",
  "level_crossing",
  "scenarios",
  "projects",
  "rolling_stock_livery",
  "round_trips",
  "search",
  "search_journeys",
  "search_journey_environment",
  "similar_trains",
  "stdcm",
  "sncf",
  "sprites",
  "stdcm_search_environment",
  "studies",
  "sub_categories",
  "temporary_speed_limits",
  "timetable",
  "train_schedule_exceptions",
  "linkings",
  "train_schedule_set",
  "train_schedule",
  "etcs_braking_curves",
  "work_schedules",
  "worker",
] as const;
const injectedRtkApi = api
  .enhanceEndpoints({
    addTagTypes,
  })
  .injectEndpoints({
    endpoints: (build) => ({
      getAssetsByFilePath: build.query<
        GetAssetsByFilePathApiResponse,
        GetAssetsByFilePathApiArg
      >({
        query: (queryArg) => ({ url: `/assets/${queryArg["*file_path"]}` }),
        providesTags: ["assets"],
      }),
      postAuthzGrants: build.mutation<
        PostAuthzGrantsApiResponse,
        PostAuthzGrantsApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/grants`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      getAuthzGroups: build.query<
        GetAuthzGroupsApiResponse,
        GetAuthzGroupsApiArg
      >({
        query: () => ({ url: `/authz/groups` }),
        providesTags: ["authz"],
      }),
      putAuthzGroups: build.mutation<
        PutAuthzGroupsApiResponse,
        PutAuthzGroupsApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/groups`,
          method: "PUT",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      deleteAuthzGroupsByGroupId: build.mutation<
        DeleteAuthzGroupsByGroupIdApiResponse,
        DeleteAuthzGroupsByGroupIdApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/groups/${queryArg.groupId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["authz"],
      }),
      getAuthzMe: build.query<GetAuthzMeApiResponse, GetAuthzMeApiArg>({
        query: () => ({ url: `/authz/me` }),
        providesTags: ["authz"],
      }),
      postAuthzMeGrants: build.mutation<
        PostAuthzMeGrantsApiResponse,
        PostAuthzMeGrantsApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/me/grants`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      getAuthzMeGroups: build.query<
        GetAuthzMeGroupsApiResponse,
        GetAuthzMeGroupsApiArg
      >({
        query: () => ({ url: `/authz/me/groups` }),
        providesTags: ["authz"],
      }),
      postAuthzMePrivileges: build.mutation<
        PostAuthzMePrivilegesApiResponse,
        PostAuthzMePrivilegesApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/me/privileges`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      getAuthzUsers: build.query<GetAuthzUsersApiResponse, GetAuthzUsersApiArg>(
        {
          query: () => ({ url: `/authz/users` }),
          providesTags: ["authz"],
        },
      ),
      postAuthzUsers: build.mutation<
        PostAuthzUsersApiResponse,
        PostAuthzUsersApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/users`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      postAuthzUsersInfo: build.query<
        PostAuthzUsersInfoApiResponse,
        PostAuthzUsersInfoApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/users/info`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["authz"],
      }),
      deleteAuthzUsersByUserId: build.mutation<
        DeleteAuthzUsersByUserIdApiResponse,
        DeleteAuthzUsersByUserIdApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/users/${queryArg.userId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["authz"],
      }),
      patchAuthzUsersByUserId: build.mutation<
        PatchAuthzUsersByUserIdApiResponse,
        PatchAuthzUsersByUserIdApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/users/${queryArg.userId}`,
          method: "PATCH",
          body: queryArg.body,
        }),
        invalidatesTags: ["authz"],
      }),
      getAuthzByResourceTypeAndResourceId: build.query<
        GetAuthzByResourceTypeAndResourceIdApiResponse,
        GetAuthzByResourceTypeAndResourceIdApiArg
      >({
        query: (queryArg) => ({
          url: `/authz/${queryArg.resourceType}/${queryArg.resourceId}`,
          params: {
            direct_grant: queryArg.directGrant,
          },
        }),
        providesTags: ["authz"],
      }),
      getCatalogEntries: build.query<
        GetCatalogEntriesApiResponse,
        GetCatalogEntriesApiArg
      >({
        query: (queryArg) => ({
          url: `/catalog_entries`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["catalog_entry"],
      }),
      postCatalogEntries: build.mutation<
        PostCatalogEntriesApiResponse,
        PostCatalogEntriesApiArg
      >({
        query: (queryArg) => ({
          url: `/catalog_entries`,
          method: "POST",
          body: queryArg.catalogEntryForm,
        }),
        invalidatesTags: ["catalog_entry"],
      }),
      putCatalogEntriesById: build.mutation<
        PutCatalogEntriesByIdApiResponse,
        PutCatalogEntriesByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/catalog_entries/${queryArg.id}`,
          method: "PUT",
          body: queryArg.catalogEntryForm,
        }),
        invalidatesTags: ["catalog_entry"],
      }),
      deleteCatalogEntriesById: build.mutation<
        DeleteCatalogEntriesByIdApiResponse,
        DeleteCatalogEntriesByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/catalog_entries/${queryArg.id}`,
          method: "DELETE",
        }),
        invalidatesTags: ["catalog_entry"],
      }),
      postDocuments: build.mutation<
        PostDocumentsApiResponse,
        PostDocumentsApiArg
      >({
        query: (queryArg) => ({
          url: `/documents`,
          method: "POST",
          body: queryArg.body,
          headers: {
            content_type: queryArg.contentType,
          },
        }),
        invalidatesTags: ["documents"],
      }),
      getDocumentsByDocumentKey: build.query<
        GetDocumentsByDocumentKeyApiResponse,
        GetDocumentsByDocumentKeyApiArg
      >({
        query: (queryArg) => ({ url: `/documents/${queryArg.documentKey}` }),
        providesTags: ["documents"],
      }),
      deleteDocumentsByDocumentKey: build.mutation<
        DeleteDocumentsByDocumentKeyApiResponse,
        DeleteDocumentsByDocumentKeyApiArg
      >({
        query: (queryArg) => ({
          url: `/documents/${queryArg.documentKey}`,
          method: "DELETE",
        }),
        invalidatesTags: ["documents"],
      }),
      getElectricalProfileSet: build.query<
        GetElectricalProfileSetApiResponse,
        GetElectricalProfileSetApiArg
      >({
        query: () => ({ url: `/electrical_profile_set` }),
        providesTags: ["electrical_profiles"],
      }),
      postElectricalProfileSet: build.mutation<
        PostElectricalProfileSetApiResponse,
        PostElectricalProfileSetApiArg
      >({
        query: (queryArg) => ({
          url: `/electrical_profile_set`,
          method: "POST",
          body: queryArg.electricalProfileSetData,
          params: {
            name: queryArg.name,
          },
        }),
        invalidatesTags: ["electrical_profiles"],
      }),
      getElectricalProfileSetByElectricalProfileSetId: build.query<
        GetElectricalProfileSetByElectricalProfileSetIdApiResponse,
        GetElectricalProfileSetByElectricalProfileSetIdApiArg
      >({
        query: (queryArg) => ({
          url: `/electrical_profile_set/${queryArg.electricalProfileSetId}`,
        }),
        providesTags: ["electrical_profiles"],
      }),
      deleteElectricalProfileSetByElectricalProfileSetId: build.mutation<
        DeleteElectricalProfileSetByElectricalProfileSetIdApiResponse,
        DeleteElectricalProfileSetByElectricalProfileSetIdApiArg
      >({
        query: (queryArg) => ({
          url: `/electrical_profile_set/${queryArg.electricalProfileSetId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["electrical_profiles"],
      }),
      getElectricalProfileSetByElectricalProfileSetIdLevelOrder: build.query<
        GetElectricalProfileSetByElectricalProfileSetIdLevelOrderApiResponse,
        GetElectricalProfileSetByElectricalProfileSetIdLevelOrderApiArg
      >({
        query: (queryArg) => ({
          url: `/electrical_profile_set/${queryArg.electricalProfileSetId}/level_order`,
        }),
        providesTags: ["electrical_profiles"],
      }),
      getHealth: build.query<GetHealthApiResponse, GetHealthApiArg>({
        query: () => ({ url: `/health` }),
        providesTags: [],
      }),
      getInfra: build.query<GetInfraApiResponse, GetInfraApiArg>({
        query: (queryArg) => ({
          url: `/infra`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["infra"],
      }),
      postInfra: build.mutation<PostInfraApiResponse, PostInfraApiArg>({
        query: (queryArg) => ({
          url: `/infra`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["infra"],
      }),
      postInfraRailjson: build.mutation<
        PostInfraRailjsonApiResponse,
        PostInfraRailjsonApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/railjson`,
          method: "POST",
          body: queryArg.railJson,
          params: {
            name: queryArg.name,
            generate_data: queryArg.generateData,
          },
        }),
        invalidatesTags: ["infra"],
      }),
      postInfraRefresh: build.mutation<
        PostInfraRefreshApiResponse,
        PostInfraRefreshApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/refresh`,
          method: "POST",
          params: {
            force: queryArg.force,
            infras: queryArg.infras,
          },
        }),
        invalidatesTags: ["infra"],
      }),
      getInfraVoltages: build.query<
        GetInfraVoltagesApiResponse,
        GetInfraVoltagesApiArg
      >({
        query: () => ({ url: `/infra/voltages` }),
        providesTags: ["infra", "rolling_stock"],
      }),
      getInfraByInfraId: build.query<
        GetInfraByInfraIdApiResponse,
        GetInfraByInfraIdApiArg
      >({
        query: (queryArg) => ({ url: `/infra/${queryArg.infraId}` }),
        providesTags: ["infra"],
      }),
      putInfraByInfraId: build.mutation<
        PutInfraByInfraIdApiResponse,
        PutInfraByInfraIdApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}`,
          method: "PUT",
          body: queryArg.body,
        }),
        invalidatesTags: ["infra"],
      }),
      postInfraByInfraId: build.mutation<
        PostInfraByInfraIdApiResponse,
        PostInfraByInfraIdApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["infra"],
      }),
      deleteInfraByInfraId: build.mutation<
        DeleteInfraByInfraIdApiResponse,
        DeleteInfraByInfraIdApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["infra"],
      }),
      getInfraByInfraIdAttachedAndTrackId: build.query<
        GetInfraByInfraIdAttachedAndTrackIdApiResponse,
        GetInfraByInfraIdAttachedAndTrackIdApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/attached/${queryArg.trackId}`,
        }),
        providesTags: ["infra"],
      }),
      getInfraByInfraIdAutoFixes: build.query<
        GetInfraByInfraIdAutoFixesApiResponse,
        GetInfraByInfraIdAutoFixesApiArg
      >({
        query: (queryArg) => ({ url: `/infra/${queryArg.infraId}/auto_fixes` }),
        providesTags: ["infra"],
      }),
      getInfraByInfraIdBbox: build.query<
        GetInfraByInfraIdBboxApiResponse,
        GetInfraByInfraIdBboxApiArg
      >({
        query: (queryArg) => ({ url: `/infra/${queryArg.infraId}/bbox` }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdClone: build.mutation<
        PostInfraByInfraIdCloneApiResponse,
        PostInfraByInfraIdCloneApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/clone`,
          method: "POST",
          params: {
            name: queryArg.name,
          },
        }),
        invalidatesTags: ["infra"],
      }),
      getInfraByInfraIdDelimitedArea: build.query<
        GetInfraByInfraIdDelimitedAreaApiResponse,
        GetInfraByInfraIdDelimitedAreaApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/delimited_area`,
          body: queryArg.body,
        }),
        providesTags: ["delimited_area"],
      }),
      getInfraByInfraIdErrors: build.query<
        GetInfraByInfraIdErrorsApiResponse,
        GetInfraByInfraIdErrorsApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/errors`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
            level: queryArg.level,
            error_type: queryArg.errorType,
            object_id: queryArg.objectId,
          },
        }),
        providesTags: ["infra"],
      }),
      getInfraByInfraIdLinesAndLineCodeBbox: build.query<
        GetInfraByInfraIdLinesAndLineCodeBboxApiResponse,
        GetInfraByInfraIdLinesAndLineCodeBboxApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/lines/${queryArg.lineCode}/bbox`,
        }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdLock: build.mutation<
        PostInfraByInfraIdLockApiResponse,
        PostInfraByInfraIdLockApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/lock`,
          method: "POST",
        }),
        invalidatesTags: ["infra"],
      }),
      postInfraByInfraIdMatchOperationalPoints: build.query<
        PostInfraByInfraIdMatchOperationalPointsApiResponse,
        PostInfraByInfraIdMatchOperationalPointsApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/match_operational_points`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdObjectsAndObjectType: build.query<
        PostInfraByInfraIdObjectsAndObjectTypeApiResponse,
        PostInfraByInfraIdObjectsAndObjectTypeApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/objects/${queryArg.objectType}`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["infra"],
      }),
      getInfraByInfraIdObjectsAndObjectTypeIds: build.query<
        GetInfraByInfraIdObjectsAndObjectTypeIdsApiResponse,
        GetInfraByInfraIdObjectsAndObjectTypeIdsApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/objects/${queryArg.objectType}/ids`,
        }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdPathProperties: build.query<
        PostInfraByInfraIdPathPropertiesApiResponse,
        PostInfraByInfraIdPathPropertiesApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/path_properties`,
          method: "POST",
          body: queryArg.pathPropertiesInput,
        }),
        providesTags: ["pathfinding"],
      }),
      postInfraByInfraIdPathfinding: build.query<
        PostInfraByInfraIdPathfindingApiResponse,
        PostInfraByInfraIdPathfindingApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/pathfinding`,
          method: "POST",
          body: queryArg.infraPathfindingInput,
          params: {
            number: queryArg["number"],
          },
        }),
        providesTags: ["infra", "pathfinding"],
      }),
      postInfraByInfraIdPathfindingBlocks: build.query<
        PostInfraByInfraIdPathfindingBlocksApiResponse,
        PostInfraByInfraIdPathfindingBlocksApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/pathfinding/blocks`,
          method: "POST",
          body: queryArg.pathfindingInput,
        }),
        providesTags: ["pathfinding"],
      }),
      getInfraByInfraIdRailjson: build.query<
        GetInfraByInfraIdRailjsonApiResponse,
        GetInfraByInfraIdRailjsonApiArg
      >({
        query: (queryArg) => ({ url: `/infra/${queryArg.infraId}/railjson` }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdRoutesNodes: build.mutation<
        PostInfraByInfraIdRoutesNodesApiResponse,
        PostInfraByInfraIdRoutesNodesApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/routes/nodes`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["infra", "routes"],
      }),
      getInfraByInfraIdRoutesTrackRanges: build.query<
        GetInfraByInfraIdRoutesTrackRangesApiResponse,
        GetInfraByInfraIdRoutesTrackRangesApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/routes/track_ranges`,
          params: {
            routes: queryArg.routes,
          },
        }),
        providesTags: ["infra", "routes"],
      }),
      getInfraByInfraIdRoutesAndWaypointTypeWaypointId: build.query<
        GetInfraByInfraIdRoutesAndWaypointTypeWaypointIdApiResponse,
        GetInfraByInfraIdRoutesAndWaypointTypeWaypointIdApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/routes/${queryArg.waypointType}/${queryArg.waypointId}`,
        }),
        providesTags: ["infra", "routes"],
      }),
      getInfraByInfraIdSpeedLimitTags: build.query<
        GetInfraByInfraIdSpeedLimitTagsApiResponse,
        GetInfraByInfraIdSpeedLimitTagsApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/speed_limit_tags`,
        }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdSplitTrackSection: build.mutation<
        PostInfraByInfraIdSplitTrackSectionApiResponse,
        PostInfraByInfraIdSplitTrackSectionApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/split_track_section`,
          method: "POST",
          body: queryArg.trackOffset,
        }),
        invalidatesTags: ["infra"],
      }),
      getInfraByInfraIdSwitchTypes: build.query<
        GetInfraByInfraIdSwitchTypesApiResponse,
        GetInfraByInfraIdSwitchTypesApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/switch_types`,
        }),
        providesTags: ["infra"],
      }),
      postInfraByInfraIdUnlock: build.mutation<
        PostInfraByInfraIdUnlockApiResponse,
        PostInfraByInfraIdUnlockApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/unlock`,
          method: "POST",
        }),
        invalidatesTags: ["infra"],
      }),
      getInfraByInfraIdVoltages: build.query<
        GetInfraByInfraIdVoltagesApiResponse,
        GetInfraByInfraIdVoltagesApiArg
      >({
        query: (queryArg) => ({
          url: `/infra/${queryArg.infraId}/voltages`,
          params: {
            include_rolling_stock_modes: queryArg.includeRollingStockModes,
          },
        }),
        providesTags: ["infra"],
      }),
      getLayersLayerByLayerSlugMvtAndViewSlug: build.query<
        GetLayersLayerByLayerSlugMvtAndViewSlugApiResponse,
        GetLayersLayerByLayerSlugMvtAndViewSlugApiArg
      >({
        query: (queryArg) => ({
          url: `/layers/layer/${queryArg.layerSlug}/mvt/${queryArg.viewSlug}`,
          params: {
            infra: queryArg.infra,
          },
        }),
        providesTags: ["layers"],
      }),
      getLayersTileByLayerSlugAndViewSlugZXY: build.query<
        GetLayersTileByLayerSlugAndViewSlugZXYApiResponse,
        GetLayersTileByLayerSlugAndViewSlugZXYApiArg
      >({
        query: (queryArg) => ({
          url: `/layers/tile/${queryArg.layerSlug}/${queryArg.viewSlug}/${queryArg.z}/${queryArg.x}/${queryArg.y}`,
          params: {
            infra: queryArg.infra,
          },
        }),
        providesTags: ["layers"],
      }),
      postLevelCrossingOccupancy: build.query<
        PostLevelCrossingOccupancyApiResponse,
        PostLevelCrossingOccupancyApiArg
      >({
        query: (queryArg) => ({
          url: `/level_crossing_occupancy`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["level_crossing"],
      }),
      getLightRollingStock: build.query<
        GetLightRollingStockApiResponse,
        GetLightRollingStockApiArg
      >({
        query: (queryArg) => ({
          url: `/light_rolling_stock`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["rolling_stock"],
      }),
      getLightRollingStockNameByRollingStockName: build.query<
        GetLightRollingStockNameByRollingStockNameApiResponse,
        GetLightRollingStockNameByRollingStockNameApiArg
      >({
        query: (queryArg) => ({
          url: `/light_rolling_stock/name/${queryArg.rollingStockName}`,
        }),
        providesTags: ["rolling_stock"],
      }),
      getLightRollingStockByRollingStockId: build.query<
        GetLightRollingStockByRollingStockIdApiResponse,
        GetLightRollingStockByRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/light_rolling_stock/${queryArg.rollingStockId}`,
        }),
        providesTags: ["rolling_stock"],
      }),
      getMacroNodes: build.query<GetMacroNodesApiResponse, GetMacroNodesApiArg>(
        {
          query: (queryArg) => ({
            url: `/macro_nodes`,
            params: {
              scenario_id: queryArg.scenarioId,
              page: queryArg.page,
              page_size: queryArg.pageSize,
            },
          }),
          providesTags: ["scenarios"],
        },
      ),
      postMacroNodes: build.mutation<
        PostMacroNodesApiResponse,
        PostMacroNodesApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_nodes`,
          method: "POST",
          body: queryArg.macroNodeBatchForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      getMacroNodesByNodeId: build.query<
        GetMacroNodesByNodeIdApiResponse,
        GetMacroNodesByNodeIdApiArg
      >({
        query: (queryArg) => ({ url: `/macro_nodes/${queryArg.nodeId}` }),
        providesTags: ["scenarios"],
      }),
      putMacroNodesByNodeId: build.mutation<
        PutMacroNodesByNodeIdApiResponse,
        PutMacroNodesByNodeIdApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_nodes/${queryArg.nodeId}`,
          method: "PUT",
          body: queryArg.macroNodeForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      deleteMacroNodesByNodeId: build.mutation<
        DeleteMacroNodesByNodeIdApiResponse,
        DeleteMacroNodesByNodeIdApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_nodes/${queryArg.nodeId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["scenarios"],
      }),
      getMacroNotes: build.query<GetMacroNotesApiResponse, GetMacroNotesApiArg>(
        {
          query: (queryArg) => ({
            url: `/macro_notes`,
            params: {
              scenario_id: queryArg.scenarioId,
              page: queryArg.page,
              page_size: queryArg.pageSize,
            },
          }),
          providesTags: ["scenarios"],
        },
      ),
      postMacroNotes: build.mutation<
        PostMacroNotesApiResponse,
        PostMacroNotesApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_notes`,
          method: "POST",
          body: queryArg.macroNoteBatchForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      getMacroNotesByNoteId: build.query<
        GetMacroNotesByNoteIdApiResponse,
        GetMacroNotesByNoteIdApiArg
      >({
        query: (queryArg) => ({ url: `/macro_notes/${queryArg.noteId}` }),
        providesTags: ["scenarios"],
      }),
      putMacroNotesByNoteId: build.mutation<
        PutMacroNotesByNoteIdApiResponse,
        PutMacroNotesByNoteIdApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_notes/${queryArg.noteId}`,
          method: "PUT",
          body: queryArg.macroNoteForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      deleteMacroNotesByNoteId: build.mutation<
        DeleteMacroNotesByNoteIdApiResponse,
        DeleteMacroNotesByNoteIdApiArg
      >({
        query: (queryArg) => ({
          url: `/macro_notes/${queryArg.noteId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["scenarios"],
      }),
      getProjects: build.query<GetProjectsApiResponse, GetProjectsApiArg>({
        query: (queryArg) => ({
          url: `/projects`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
            ordering: queryArg.ordering,
          },
        }),
        providesTags: ["projects"],
      }),
      postProjects: build.mutation<PostProjectsApiResponse, PostProjectsApiArg>(
        {
          query: (queryArg) => ({
            url: `/projects`,
            method: "POST",
            body: queryArg.projectCreateForm,
          }),
          invalidatesTags: ["projects"],
        },
      ),
      getProjectsByProjectId: build.query<
        GetProjectsByProjectIdApiResponse,
        GetProjectsByProjectIdApiArg
      >({
        query: (queryArg) => ({ url: `/projects/${queryArg.projectId}` }),
        providesTags: ["projects"],
      }),
      deleteProjectsByProjectId: build.mutation<
        DeleteProjectsByProjectIdApiResponse,
        DeleteProjectsByProjectIdApiArg
      >({
        query: (queryArg) => ({
          url: `/projects/${queryArg.projectId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["projects"],
      }),
      patchProjectsByProjectId: build.mutation<
        PatchProjectsByProjectIdApiResponse,
        PatchProjectsByProjectIdApiArg
      >({
        query: (queryArg) => ({
          url: `/projects/${queryArg.projectId}`,
          method: "PATCH",
          body: queryArg.projectPatchForm,
        }),
        invalidatesTags: ["projects"],
      }),
      postRollingStock: build.mutation<
        PostRollingStockApiResponse,
        PostRollingStockApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock`,
          method: "POST",
          body: queryArg.rollingStockForm,
          params: {
            locked: queryArg.locked,
          },
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      getRollingStockNameByRollingStockName: build.query<
        GetRollingStockNameByRollingStockNameApiResponse,
        GetRollingStockNameByRollingStockNameApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/name/${queryArg.rollingStockName}`,
        }),
        providesTags: ["rolling_stock"],
      }),
      getRollingStockPowerRestrictions: build.query<
        GetRollingStockPowerRestrictionsApiResponse,
        GetRollingStockPowerRestrictionsApiArg
      >({
        query: () => ({ url: `/rolling_stock/power_restrictions` }),
        providesTags: ["rolling_stock"],
      }),
      getRollingStockByRollingStockId: build.query<
        GetRollingStockByRollingStockIdApiResponse,
        GetRollingStockByRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}`,
        }),
        providesTags: ["rolling_stock"],
      }),
      putRollingStockByRollingStockId: build.mutation<
        PutRollingStockByRollingStockIdApiResponse,
        PutRollingStockByRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}`,
          method: "PUT",
          body: queryArg.rollingStockForm,
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      deleteRollingStockByRollingStockId: build.mutation<
        DeleteRollingStockByRollingStockIdApiResponse,
        DeleteRollingStockByRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}`,
          method: "DELETE",
          params: {
            force: queryArg.force,
          },
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      postRollingStockByRollingStockIdLivery: build.mutation<
        PostRollingStockByRollingStockIdLiveryApiResponse,
        PostRollingStockByRollingStockIdLiveryApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}/livery`,
          method: "POST",
          body: queryArg.rollingStockLiveryCreateForm,
        }),
        invalidatesTags: ["rolling_stock", "rolling_stock_livery"],
      }),
      patchRollingStockByRollingStockIdLocked: build.mutation<
        PatchRollingStockByRollingStockIdLockedApiResponse,
        PatchRollingStockByRollingStockIdLockedApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}/locked`,
          method: "PATCH",
          body: queryArg.rollingStockLockedUpdateForm,
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      getRollingStockByRollingStockIdUsage: build.query<
        GetRollingStockByRollingStockIdUsageApiResponse,
        GetRollingStockByRollingStockIdUsageApiArg
      >({
        query: (queryArg) => ({
          url: `/rolling_stock/${queryArg.rollingStockId}/usage`,
        }),
        providesTags: ["rolling_stock"],
      }),
      postRoundTrips: build.mutation<
        PostRoundTripsApiResponse,
        PostRoundTripsApiArg
      >({
        query: (queryArg) => ({
          url: `/round_trips`,
          method: "POST",
          body: queryArg.roundTrips,
        }),
        invalidatesTags: ["round_trips"],
      }),
      postRoundTripsDelete: build.mutation<
        PostRoundTripsDeleteApiResponse,
        PostRoundTripsDeleteApiArg
      >({
        query: (queryArg) => ({
          url: `/round_trips/delete`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["round_trips"],
      }),
      getScenarios: build.query<GetScenariosApiResponse, GetScenariosApiArg>({
        query: (queryArg) => ({
          url: `/scenarios`,
          params: {
            study_id: queryArg.studyId,
            page: queryArg.page,
            page_size: queryArg.pageSize,
            ordering: queryArg.ordering,
          },
        }),
        providesTags: ["scenarios"],
      }),
      postScenarios: build.mutation<
        PostScenariosApiResponse,
        PostScenariosApiArg
      >({
        query: (queryArg) => ({
          url: `/scenarios`,
          method: "POST",
          body: queryArg.scenarioCreateForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      getScenariosByScenarioId: build.query<
        GetScenariosByScenarioIdApiResponse,
        GetScenariosByScenarioIdApiArg
      >({
        query: (queryArg) => ({ url: `/scenarios/${queryArg.scenarioId}` }),
        providesTags: ["scenarios"],
      }),
      deleteScenariosByScenarioId: build.mutation<
        DeleteScenariosByScenarioIdApiResponse,
        DeleteScenariosByScenarioIdApiArg
      >({
        query: (queryArg) => ({
          url: `/scenarios/${queryArg.scenarioId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["scenarios"],
      }),
      patchScenariosByScenarioId: build.mutation<
        PatchScenariosByScenarioIdApiResponse,
        PatchScenariosByScenarioIdApiArg
      >({
        query: (queryArg) => ({
          url: `/scenarios/${queryArg.scenarioId}`,
          method: "PATCH",
          body: queryArg.scenarioPatchForm,
        }),
        invalidatesTags: ["scenarios"],
      }),
      getScenariosByScenarioIdEvents: build.query<
        GetScenariosByScenarioIdEventsApiResponse,
        GetScenariosByScenarioIdEventsApiArg
      >({
        query: (queryArg) => ({
          url: `/scenarios/${queryArg.scenarioId}/events`,
        }),
        providesTags: ["scenarios"],
      }),
      postScenariosByScenarioIdMatchMacroNodes: build.query<
        PostScenariosByScenarioIdMatchMacroNodesApiResponse,
        PostScenariosByScenarioIdMatchMacroNodesApiArg
      >({
        query: (queryArg) => ({
          url: `/scenarios/${queryArg.scenarioId}/match_macro_nodes`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["scenarios"],
      }),
      postSearch: build.query<PostSearchApiResponse, PostSearchApiArg>({
        query: (queryArg) => ({
          url: `/search`,
          method: "POST",
          body: queryArg.searchPayload,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["search"],
      }),
      postSearchJourneys: build.mutation<
        PostSearchJourneysApiResponse,
        PostSearchJourneysApiArg
      >({
        query: (queryArg) => ({
          url: `/search_journeys`,
          method: "POST",
          body: queryArg.journeySearchQuery,
        }),
        invalidatesTags: ["search_journeys"],
      }),
      getSearchJourneysSearchEnvironment: build.query<
        GetSearchJourneysSearchEnvironmentApiResponse,
        GetSearchJourneysSearchEnvironmentApiArg
      >({
        query: () => ({ url: `/search_journeys/search_environment` }),
        providesTags: ["search_journey_environment"],
      }),
      postSimilarTrains: build.mutation<
        PostSimilarTrainsApiResponse,
        PostSimilarTrainsApiArg
      >({
        query: (queryArg) => ({
          url: `/similar_trains`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["similar_trains", "stdcm", "sncf"],
      }),
      getSpritesSignalingSystems: build.query<
        GetSpritesSignalingSystemsApiResponse,
        GetSpritesSignalingSystemsApiArg
      >({
        query: () => ({ url: `/sprites/signaling_systems` }),
        providesTags: ["sprites"],
      }),
      getStdcmDebugDataByTraceId: build.query<
        GetStdcmDebugDataByTraceIdApiResponse,
        GetStdcmDebugDataByTraceIdApiArg
      >({
        query: (queryArg) => ({ url: `/stdcm/debug_data/${queryArg.traceId}` }),
        providesTags: ["stdcm"],
      }),
      getStdcmSearchEnvironment: build.query<
        GetStdcmSearchEnvironmentApiResponse,
        GetStdcmSearchEnvironmentApiArg
      >({
        query: () => ({ url: `/stdcm/search_environment` }),
        providesTags: ["stdcm_search_environment"],
      }),
      postStdcmSearchEnvironment: build.mutation<
        PostStdcmSearchEnvironmentApiResponse,
        PostStdcmSearchEnvironmentApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm/search_environment`,
          method: "POST",
          body: queryArg.stdcmSearchEnvironmentCreateForm,
        }),
        invalidatesTags: ["stdcm_search_environment"],
      }),
      getStdcmSearchEnvironmentList: build.query<
        GetStdcmSearchEnvironmentListApiResponse,
        GetStdcmSearchEnvironmentListApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm/search_environment/list`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["stdcm_search_environment"],
      }),
      deleteStdcmSearchEnvironmentByEnvId: build.mutation<
        DeleteStdcmSearchEnvironmentByEnvIdApiResponse,
        DeleteStdcmSearchEnvironmentByEnvIdApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm/search_environment/${queryArg.envId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["stdcm_search_environment"],
      }),
      getStdcmRequests: build.query<
        GetStdcmRequestsApiResponse,
        GetStdcmRequestsApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm_requests`,
          params: {
            by: queryArg.by,
            after: queryArg.after,
            limit: queryArg.limit,
          },
        }),
        providesTags: ["stdcm"],
      }),
      postStdcmRequests: build.mutation<
        PostStdcmRequestsApiResponse,
        PostStdcmRequestsApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm_requests`,
          method: "POST",
          body: queryArg.stdcmRequestForm,
        }),
        invalidatesTags: ["stdcm"],
      }),
      deleteStdcmRequestsById: build.mutation<
        DeleteStdcmRequestsByIdApiResponse,
        DeleteStdcmRequestsByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/stdcm_requests/${queryArg.id}`,
          method: "DELETE",
        }),
        invalidatesTags: ["stdcm"],
      }),
      getStudies: build.query<GetStudiesApiResponse, GetStudiesApiArg>({
        query: (queryArg) => ({
          url: `/studies`,
          params: {
            project_id: queryArg.projectId,
            page: queryArg.page,
            page_size: queryArg.pageSize,
            ordering: queryArg.ordering,
          },
        }),
        providesTags: ["studies"],
      }),
      postStudies: build.mutation<PostStudiesApiResponse, PostStudiesApiArg>({
        query: (queryArg) => ({
          url: `/studies`,
          method: "POST",
          body: queryArg.studyCreateForm,
        }),
        invalidatesTags: ["studies"],
      }),
      getStudiesByStudyId: build.query<
        GetStudiesByStudyIdApiResponse,
        GetStudiesByStudyIdApiArg
      >({
        query: (queryArg) => ({ url: `/studies/${queryArg.studyId}` }),
        providesTags: ["studies"],
      }),
      deleteStudiesByStudyId: build.mutation<
        DeleteStudiesByStudyIdApiResponse,
        DeleteStudiesByStudyIdApiArg
      >({
        query: (queryArg) => ({
          url: `/studies/${queryArg.studyId}`,
          method: "DELETE",
        }),
        invalidatesTags: ["studies"],
      }),
      patchStudiesByStudyId: build.mutation<
        PatchStudiesByStudyIdApiResponse,
        PatchStudiesByStudyIdApiArg
      >({
        query: (queryArg) => ({
          url: `/studies/${queryArg.studyId}`,
          method: "PATCH",
          body: queryArg.studyPatchForm,
        }),
        invalidatesTags: ["studies"],
      }),
      getSubCategory: build.query<
        GetSubCategoryApiResponse,
        GetSubCategoryApiArg
      >({
        query: (queryArg) => ({
          url: `/sub_category`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["sub_categories"],
      }),
      postSubCategory: build.mutation<
        PostSubCategoryApiResponse,
        PostSubCategoryApiArg
      >({
        query: (queryArg) => ({
          url: `/sub_category`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["sub_categories"],
      }),
      deleteSubCategoryByCode: build.mutation<
        DeleteSubCategoryByCodeApiResponse,
        DeleteSubCategoryByCodeApiArg
      >({
        query: (queryArg) => ({
          url: `/sub_category/${queryArg.code}`,
          method: "DELETE",
        }),
        invalidatesTags: ["sub_categories"],
      }),
      postTemporarySpeedLimitGroup: build.mutation<
        PostTemporarySpeedLimitGroupApiResponse,
        PostTemporarySpeedLimitGroupApiArg
      >({
        query: (queryArg) => ({
          url: `/temporary_speed_limit_group`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["temporary_speed_limits"],
      }),
      getTimetable: build.query<GetTimetableApiResponse, GetTimetableApiArg>({
        query: (queryArg) => ({
          url: `/timetable`,
          params: {
            type: queryArg["type"],
            is_train_schedule_set: queryArg.isTrainScheduleSet,
            catalog_entry_id: queryArg.catalogEntryId,
            published: queryArg.published,
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["timetable"],
      }),
      postTimetable: build.mutation<
        PostTimetableApiResponse,
        PostTimetableApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable`,
          method: "POST",
          body: queryArg.timetableForm,
        }),
        invalidatesTags: ["timetable"],
      }),
      getTimetableById: build.query<
        GetTimetableByIdApiResponse,
        GetTimetableByIdApiArg
      >({
        query: (queryArg) => ({ url: `/timetable/${queryArg.id}` }),
        providesTags: ["timetable"],
      }),
      deleteTimetableById: build.mutation<
        DeleteTimetableByIdApiResponse,
        DeleteTimetableByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}`,
          method: "DELETE",
        }),
        invalidatesTags: ["timetable"],
      }),
      patchTimetableById: build.mutation<
        PatchTimetableByIdApiResponse,
        PatchTimetableByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}`,
          method: "PATCH",
          body: queryArg.timetablePatchForm,
        }),
        invalidatesTags: ["timetable"],
      }),
      getTimetableByIdConflicts: build.query<
        GetTimetableByIdConflictsApiResponse,
        GetTimetableByIdConflictsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/conflicts`,
          params: {
            infra_id: queryArg.infraId,
            electrical_profile_set_id: queryArg.electricalProfileSetId,
          },
        }),
        providesTags: ["timetable"],
      }),
      putTimetableByIdInners: build.mutation<
        PutTimetableByIdInnersApiResponse,
        PutTimetableByIdInnersApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/inners`,
          method: "PUT",
          body: queryArg.body,
        }),
        invalidatesTags: ["timetable"],
      }),
      postTimetableByIdPathStepsLocalTrackNames: build.query<
        PostTimetableByIdPathStepsLocalTrackNamesApiResponse,
        PostTimetableByIdPathStepsLocalTrackNamesApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/path_steps/local_track_names`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["timetable"],
      }),
      getTimetableByIdRequirements: build.query<
        GetTimetableByIdRequirementsApiResponse,
        GetTimetableByIdRequirementsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/requirements`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
            infra_id: queryArg.infraId,
            electrical_profile_set_id: queryArg.electricalProfileSetId,
          },
        }),
        providesTags: ["timetable"],
      }),
      getTimetableByIdRoundTrips: build.query<
        GetTimetableByIdRoundTripsApiResponse,
        GetTimetableByIdRoundTripsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/round_trips`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["timetable", "round_trips"],
      }),
      postTimetableByIdStdcm: build.mutation<
        PostTimetableByIdStdcmApiResponse,
        PostTimetableByIdStdcmApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/stdcm`,
          method: "POST",
          body: queryArg.body,
          headers: {
            "x-osrd-stdcm-fallback": queryArg["x-osrd-stdcm-fallback"],
          },
          params: {
            infra: queryArg.infra,
          },
        }),
        invalidatesTags: ["stdcm"],
      }),
      postTimetableByIdTrainScheduleException: build.mutation<
        PostTimetableByIdTrainScheduleExceptionApiResponse,
        PostTimetableByIdTrainScheduleExceptionApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedule_exception`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule_exceptions"],
      }),
      postTimetableByIdTrainScheduleLinkings: build.mutation<
        PostTimetableByIdTrainScheduleLinkingsApiResponse,
        PostTimetableByIdTrainScheduleLinkingsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedule_linkings`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["linkings"],
      }),
      getTimetableByIdTrainScheduleSets: build.query<
        GetTimetableByIdTrainScheduleSetsApiResponse,
        GetTimetableByIdTrainScheduleSetsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedule_sets`,
        }),
        providesTags: ["timetable", "train_schedule_set"],
      }),
      postTimetableByIdTrainScheduleSets: build.mutation<
        PostTimetableByIdTrainScheduleSetsApiResponse,
        PostTimetableByIdTrainScheduleSetsApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedule_sets`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["timetable", "train_schedule_set"],
      }),
      getTimetableByIdTrainSchedules: build.query<
        GetTimetableByIdTrainSchedulesApiResponse,
        GetTimetableByIdTrainSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedules`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["timetable"],
      }),
      postTimetableByIdTrainSchedules: build.mutation<
        PostTimetableByIdTrainSchedulesApiResponse,
        PostTimetableByIdTrainSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedules`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["timetable", "train_schedule"],
      }),
      getTimetableByIdTrainSchedulesAndTrainScheduleId: build.query<
        GetTimetableByIdTrainSchedulesAndTrainScheduleIdApiResponse,
        GetTimetableByIdTrainSchedulesAndTrainScheduleIdApiArg
      >({
        query: (queryArg) => ({
          url: `/timetable/${queryArg.id}/train_schedules/${queryArg.trainScheduleId}`,
        }),
        providesTags: ["timetable", "train_schedule"],
      }),
      getTowedRollingStock: build.query<
        GetTowedRollingStockApiResponse,
        GetTowedRollingStockApiArg
      >({
        query: (queryArg) => ({
          url: `/towed_rolling_stock`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["rolling_stock"],
      }),
      postTowedRollingStock: build.mutation<
        PostTowedRollingStockApiResponse,
        PostTowedRollingStockApiArg
      >({
        query: (queryArg) => ({
          url: `/towed_rolling_stock`,
          method: "POST",
          body: queryArg.towedRollingStockForm,
          params: {
            locked: queryArg.locked,
          },
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      getTowedRollingStockByTowedRollingStockId: build.query<
        GetTowedRollingStockByTowedRollingStockIdApiResponse,
        GetTowedRollingStockByTowedRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/towed_rolling_stock/${queryArg.towedRollingStockId}`,
        }),
        providesTags: ["rolling_stock"],
      }),
      putTowedRollingStockByTowedRollingStockId: build.mutation<
        PutTowedRollingStockByTowedRollingStockIdApiResponse,
        PutTowedRollingStockByTowedRollingStockIdApiArg
      >({
        query: (queryArg) => ({
          url: `/towed_rolling_stock/${queryArg.towedRollingStockId}`,
          method: "PUT",
          body: queryArg.towedRollingStockForm,
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      patchTowedRollingStockByTowedRollingStockIdLocked: build.mutation<
        PatchTowedRollingStockByTowedRollingStockIdLockedApiResponse,
        PatchTowedRollingStockByTowedRollingStockIdLockedApiArg
      >({
        query: (queryArg) => ({
          url: `/towed_rolling_stock/${queryArg.towedRollingStockId}/locked`,
          method: "PATCH",
          body: queryArg.towedRollingStockLockedForm,
        }),
        invalidatesTags: ["rolling_stock"],
      }),
      putTrainScheduleExceptionById: build.mutation<
        PutTrainScheduleExceptionByIdApiResponse,
        PutTrainScheduleExceptionByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_exception/${queryArg.id}`,
          method: "PUT",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule_exceptions"],
      }),
      postTrainScheduleExceptionsDelete: build.mutation<
        PostTrainScheduleExceptionsDeleteApiResponse,
        PostTrainScheduleExceptionsDeleteApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_exceptions/delete`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule_exceptions"],
      }),
      getTrainScheduleSets: build.query<
        GetTrainScheduleSetsApiResponse,
        GetTrainScheduleSetsApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets`,
          params: {
            catalog_entry_id: queryArg.catalogEntryId,
            published: queryArg.published,
            type: queryArg["type"],
          },
        }),
        providesTags: ["train_schedule_set"],
      }),
      postTrainScheduleSets: build.mutation<
        PostTrainScheduleSetsApiResponse,
        PostTrainScheduleSetsApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets`,
          method: "POST",
          body: queryArg.trainScheduleSetForm,
        }),
        invalidatesTags: ["train_schedule_set"],
      }),
      getTrainScheduleSetsById: build.query<
        GetTrainScheduleSetsByIdApiResponse,
        GetTrainScheduleSetsByIdApiArg
      >({
        query: (queryArg) => ({ url: `/train_schedule_sets/${queryArg.id}` }),
        providesTags: ["train_schedule_set"],
      }),
      putTrainScheduleSetsById: build.mutation<
        PutTrainScheduleSetsByIdApiResponse,
        PutTrainScheduleSetsByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets/${queryArg.id}`,
          method: "PUT",
          body: queryArg.trainScheduleSetUpdateForm,
        }),
        invalidatesTags: ["train_schedule_set"],
      }),
      deleteTrainScheduleSetsById: build.mutation<
        DeleteTrainScheduleSetsByIdApiResponse,
        DeleteTrainScheduleSetsByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets/${queryArg.id}`,
          method: "DELETE",
        }),
        invalidatesTags: ["train_schedule_set"],
      }),
      getTrainScheduleSetsByIdTrainSchedules: build.query<
        GetTrainScheduleSetsByIdTrainSchedulesApiResponse,
        GetTrainScheduleSetsByIdTrainSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets/${queryArg.id}/train_schedules`,
        }),
        providesTags: ["train_schedule_set", "train_schedule"],
      }),
      postTrainScheduleSetsByIdTrainSchedules: build.mutation<
        PostTrainScheduleSetsByIdTrainSchedulesApiResponse,
        PostTrainScheduleSetsByIdTrainSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedule_sets/${queryArg.id}/train_schedules`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule_set", "train_schedule"],
      }),
      deleteTrainSchedules: build.mutation<
        DeleteTrainSchedulesApiResponse,
        DeleteTrainSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules`,
          method: "DELETE",
          body: queryArg.body,
        }),
        invalidatesTags: ["timetable", "train_schedule"],
      }),
      postTrainSchedulesLinkings: build.query<
        PostTrainSchedulesLinkingsApiResponse,
        PostTrainSchedulesLinkingsApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/linkings`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["linkings"],
      }),
      postTrainSchedulesLinkingsDelete: build.mutation<
        PostTrainSchedulesLinkingsDeleteApiResponse,
        PostTrainSchedulesLinkingsDeleteApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/linkings/delete`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["linkings"],
      }),
      patchTrainSchedulesMove: build.mutation<
        PatchTrainSchedulesMoveApiResponse,
        PatchTrainSchedulesMoveApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/move`,
          method: "PATCH",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule"],
      }),
      postTrainSchedulesOccupancyBlocks: build.query<
        PostTrainSchedulesOccupancyBlocksApiResponse,
        PostTrainSchedulesOccupancyBlocksApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/occupancy_blocks`,
          method: "POST",
          body: queryArg.occupancyBlockForm,
        }),
        providesTags: ["train_schedule"],
      }),
      postTrainSchedulesProjectPath: build.query<
        PostTrainSchedulesProjectPathApiResponse,
        PostTrainSchedulesProjectPathApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/project_path`,
          method: "POST",
          body: queryArg.projectPathForm,
        }),
        providesTags: ["train_schedule"],
      }),
      postTrainSchedulesProjectPathOp: build.query<
        PostTrainSchedulesProjectPathOpApiResponse,
        PostTrainSchedulesProjectPathOpApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/project_path_op`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["train_schedule"],
      }),
      postTrainSchedulesSimulationSummary: build.query<
        PostTrainSchedulesSimulationSummaryApiResponse,
        PostTrainSchedulesSimulationSummaryApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/simulation_summary`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["train_schedule"],
      }),
      postTrainSchedulesTrackOccupancy: build.mutation<
        PostTrainSchedulesTrackOccupancyApiResponse,
        PostTrainSchedulesTrackOccupancyApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/track_occupancy`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["train_schedule"],
      }),
      getTrainSchedulesById: build.query<
        GetTrainSchedulesByIdApiResponse,
        GetTrainSchedulesByIdApiArg
      >({
        query: (queryArg) => ({ url: `/train_schedules/${queryArg.id}` }),
        providesTags: ["timetable", "train_schedule"],
      }),
      putTrainSchedulesById: build.mutation<
        PutTrainSchedulesByIdApiResponse,
        PutTrainSchedulesByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/${queryArg.id}`,
          method: "PUT",
          body: queryArg.trainSchedule,
        }),
        invalidatesTags: ["timetable", "train_schedule"],
      }),
      getTrainSchedulesByIdEtcsBrakingCurves: build.query<
        GetTrainSchedulesByIdEtcsBrakingCurvesApiResponse,
        GetTrainSchedulesByIdEtcsBrakingCurvesApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/${queryArg.id}/etcs_braking_curves`,
          params: {
            infra_id: queryArg.infraId,
            electrical_profile_set_id: queryArg.electricalProfileSetId,
            exception_id: queryArg.exceptionId,
          },
        }),
        providesTags: ["train_schedule", "etcs_braking_curves"],
      }),
      getTrainSchedulesByIdPath: build.query<
        GetTrainSchedulesByIdPathApiResponse,
        GetTrainSchedulesByIdPathApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/${queryArg.id}/path`,
          params: {
            infra_id: queryArg.infraId,
            exception_id: queryArg.exceptionId,
            begin_index: queryArg.beginIndex,
            end_index: queryArg.endIndex,
          },
        }),
        providesTags: ["train_schedule", "pathfinding"],
      }),
      getTrainSchedulesByIdSimulation: build.query<
        GetTrainSchedulesByIdSimulationApiResponse,
        GetTrainSchedulesByIdSimulationApiArg
      >({
        query: (queryArg) => ({
          url: `/train_schedules/${queryArg.id}/simulation`,
          params: {
            infra_id: queryArg.infraId,
            electrical_profile_set_id: queryArg.electricalProfileSetId,
            exception_id: queryArg.exceptionId,
          },
        }),
        providesTags: ["train_schedule"],
      }),
      getVersion: build.query<GetVersionApiResponse, GetVersionApiArg>({
        query: () => ({ url: `/version` }),
        providesTags: [],
      }),
      postWorkSchedules: build.mutation<
        PostWorkSchedulesApiResponse,
        PostWorkSchedulesApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["work_schedules"],
      }),
      getWorkSchedulesGroup: build.query<
        GetWorkSchedulesGroupApiResponse,
        GetWorkSchedulesGroupApiArg
      >({
        query: () => ({ url: `/work_schedules/group` }),
        providesTags: ["work_schedules"],
      }),
      postWorkSchedulesGroup: build.mutation<
        PostWorkSchedulesGroupApiResponse,
        PostWorkSchedulesGroupApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules/group`,
          method: "POST",
          body: queryArg.body,
        }),
        invalidatesTags: ["work_schedules"],
      }),
      getWorkSchedulesGroupById: build.query<
        GetWorkSchedulesGroupByIdApiResponse,
        GetWorkSchedulesGroupByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules/group/${queryArg.id}`,
          params: {
            page: queryArg.page,
            page_size: queryArg.pageSize,
          },
        }),
        providesTags: ["work_schedules"],
      }),
      putWorkSchedulesGroupById: build.mutation<
        PutWorkSchedulesGroupByIdApiResponse,
        PutWorkSchedulesGroupByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules/group/${queryArg.id}`,
          method: "PUT",
          body: queryArg.body,
        }),
        invalidatesTags: ["work_schedules"],
      }),
      deleteWorkSchedulesGroupById: build.mutation<
        DeleteWorkSchedulesGroupByIdApiResponse,
        DeleteWorkSchedulesGroupByIdApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules/group/${queryArg.id}`,
          method: "DELETE",
        }),
        invalidatesTags: ["work_schedules"],
      }),
      postWorkSchedulesProjectPath: build.query<
        PostWorkSchedulesProjectPathApiResponse,
        PostWorkSchedulesProjectPathApiArg
      >({
        query: (queryArg) => ({
          url: `/work_schedules/project_path`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["work_schedules"],
      }),
      postWorkerLoad: build.query<
        PostWorkerLoadApiResponse,
        PostWorkerLoadApiArg
      >({
        query: (queryArg) => ({
          url: `/worker_load`,
          method: "POST",
          body: queryArg.body,
        }),
        providesTags: ["worker"],
      }),
    }),
    overrideExisting: false,
  });
export { injectedRtkApi as generatedEditoastApi };
export type GetAssetsByFilePathApiResponse = unknown;
export type GetAssetsByFilePathApiArg = {
  /** File path */
  "*file_path": string;
};
export type PostAuthzGrantsApiResponse = unknown;
export type PostAuthzGrantsApiArg = {
  /** List of new authorization to add or to remove (i.e. grants a resource to a person) */
  body:
    | {
        grant: GrantBody[];
      }
    | {
        revoke: RevokeBody[];
      };
};
export type GetAuthzGroupsApiResponse = /** status 200 List all the groups */ {
  id: number;
  name: string;
}[];
export type GetAuthzGroupsApiArg = void;
export type PutAuthzGroupsApiResponse = /** status 201 Group created */ {
  id: number;
  name: string;
  roles: Role[];
};
export type PutAuthzGroupsApiArg = {
  /** Group to create with its roles */
  body: {
    name: string;
    roles: Role[];
  };
};
export type DeleteAuthzGroupsByGroupIdApiResponse = unknown;
export type DeleteAuthzGroupsByGroupIdApiArg = {
  groupId: number;
};
export type GetAuthzMeApiResponse =
  /** status 200 Get the info of the current user */ {
    id: number;
    name: string;
    roles: Role[];
  };
export type GetAuthzMeApiArg = void;
export type PostAuthzMeGrantsApiResponse =
  /** status 200 Get grants info of the current user for the given resources in body */ {
    [key: string]: {
      grant: StandardGrant;
      id: number;
    }[];
  };
export type PostAuthzMeGrantsApiArg = {
  /** HashMap of resource type with a list of resource id to get the grants for. If a resource doesn't exist, it will be omitted. */
  body: {
    [key: string]: number[];
  };
};
export type GetAuthzMeGroupsApiResponse =
  /** status 200 Get the groups of the current user */ {
    id: number;
    name: string;
  }[];
export type GetAuthzMeGroupsApiArg = void;
export type PostAuthzMePrivilegesApiResponse =
  /** status 200 The privileges of the user sending the request over each requested resource. The resource is omitted if it does not exist. An empty privileges list is returned if the user has no privileges over it. */ {
    [key: string]: {
      privileges: StandardPrivilege[];
      resource_id: number;
    }[];
  };
export type PostAuthzMePrivilegesApiArg = {
  /** The resources of which to get the request sender's privileges. */
  body: {
    [key: string]: number[];
  };
};
export type GetAuthzUsersApiResponse = /** status 200 List all the users */ {
  direct_roles: Role[];
  effective_roles: Role[];
  groups: {
    id: number;
    name: string;
  }[];
  id: number;
  identities: string[];
  name: string;
}[];
export type GetAuthzUsersApiArg = void;
export type PostAuthzUsersApiResponse = /** status 201 User created */ {
  groups: {
    id: number;
    name: string;
  }[];
  id: number;
  identities: string[];
  name: string;
  roles: Role[];
};
export type PostAuthzUsersApiArg = {
  /** User to create, with its identities, groups, and roles */
  body: {
    groups: number[];
    identities: string[];
    name: string;
    roles: Role[];
  };
};
export type PostAuthzUsersInfoApiResponse =
  /** status 200 Get information on a list of users */ {
    groups: {
      id: number;
      name: string;
    }[];
    id: number;
    identities: string[];
    name: string;
    roles: Role[];
  }[];
export type PostAuthzUsersInfoApiArg = {
  /** A list of user IDs and identities to get information on */
  body: {
    identities?: string[];
    ids?: number[];
  };
};
export type DeleteAuthzUsersByUserIdApiResponse = unknown;
export type DeleteAuthzUsersByUserIdApiArg = {
  userId: number;
};
export type PatchAuthzUsersByUserIdApiResponse =
  /** status 200 The updated user */ {
    groups: {
      id: number;
      name: string;
    }[];
    id: number;
    identities: string[];
    name: string;
    roles: Role[];
  };
export type PatchAuthzUsersByUserIdApiArg = {
  userId: number;
  /** The new values for the user to update */
  body: {
    groups: number[];
    identities: string[];
    name: string;
    roles: Role[];
  };
};
export type GetAuthzByResourceTypeAndResourceIdApiResponse =
  /** status 200 List of users and groups that have a grant on the resource. */ {
    grant: StandardGrant;
    id: number;
    name: string;
    type: SubjectType;
  }[];
export type GetAuthzByResourceTypeAndResourceIdApiArg = {
  resourceType: ResourceType;
  resourceId: number;
  directGrant?: boolean;
};
export type GetCatalogEntriesApiResponse =
  /** status 200 List of catalog entries */ PaginationStats & {
    results: CatalogEntry[];
  };
export type GetCatalogEntriesApiArg = {
  page?: number;
  pageSize?: number;
};
export type PostCatalogEntriesApiResponse =
  /** status 201 Catalog entry */ CatalogEntry;
export type PostCatalogEntriesApiArg = {
  catalogEntryForm: CatalogEntryForm;
};
export type PutCatalogEntriesByIdApiResponse =
  /** status 200 Catalog entry */ CatalogEntry;
export type PutCatalogEntriesByIdApiArg = {
  /** A catalog entry ID */
  id: number;
  catalogEntryForm: CatalogEntryForm;
};
export type DeleteCatalogEntriesByIdApiResponse = unknown;
export type DeleteCatalogEntriesByIdApiArg = {
  /** A catalog entry ID */
  id: number;
};
export type PostDocumentsApiResponse =
  /** status 201 The document was created */ NewDocumentResponse;
export type PostDocumentsApiArg = {
  /** The document's content type */
  contentType: string;
  body: string;
};
export type GetDocumentsByDocumentKeyApiResponse =
  /** status 200 Document content */ string;
export type GetDocumentsByDocumentKeyApiArg = {
  /** The document's key */
  documentKey: number;
};
export type DeleteDocumentsByDocumentKeyApiResponse = unknown;
export type DeleteDocumentsByDocumentKeyApiArg = {
  /** The document's key */
  documentKey: number;
};
export type GetElectricalProfileSetApiResponse =
  /** status 200 The list of ids and names of electrical profile sets available */ LightElectricalProfileSet[];
export type GetElectricalProfileSetApiArg = void;
export type PostElectricalProfileSetApiResponse =
  /** status 200 The list of ids and names of electrical profile sets available */ ElectricalProfileSet;
export type PostElectricalProfileSetApiArg = {
  name: string;
  electricalProfileSetData: ElectricalProfileSetData;
};
export type GetElectricalProfileSetByElectricalProfileSetIdApiResponse =
  /** status 200 The list of electrical profiles in the set */ ElectricalProfileSetData;
export type GetElectricalProfileSetByElectricalProfileSetIdApiArg = {
  electricalProfileSetId: number;
};
export type DeleteElectricalProfileSetByElectricalProfileSetIdApiResponse =
  unknown;
export type DeleteElectricalProfileSetByElectricalProfileSetIdApiArg = {
  electricalProfileSetId: number;
};
export type GetElectricalProfileSetByElectricalProfileSetIdLevelOrderApiResponse =
  /** status 200 A dictionary mapping electrification modes to a list of electrical profiles ordered by decreasing strength */ {
    [key: string]: LevelValues;
  };
export type GetElectricalProfileSetByElectricalProfileSetIdLevelOrderApiArg = {
  electricalProfileSetId: number;
};
export type GetHealthApiResponse =
  /** status 200 Check if Editoast is running correctly */ string;
export type GetHealthApiArg = void;
export type GetInfraApiResponse =
  /** status 200 All infras, paginated */ PaginationStats & {
    results: Infra[];
  };
export type GetInfraApiArg = {
  page?: number;
  pageSize?: number;
};
export type PostInfraApiResponse = /** status 201 The created infra */ Infra;
export type PostInfraApiArg = {
  body: {
    /** The name to give to the new infra */
    name: string;
  };
};
export type PostInfraRailjsonApiResponse =
  /** status 201 The imported infra id */ {
    infra: number;
  };
export type PostInfraRailjsonApiArg = {
  /** The name of the infrastructure. */
  name: string;
  /** Flag indicating whether to generate data. */
  generateData?: boolean;
  railJson: RailJson;
};
export type PostInfraRefreshApiResponse = /** status 200  */ {
  /** The list of infras that were refreshed successfully */
  infra_refreshed: number[];
};
export type PostInfraRefreshApiArg = {
  force?: boolean;
  /** A comma-separated list of infra IDs to refresh
    
    If not provided, all available infras will be refreshed. */
  infras?: number[];
};
export type GetInfraVoltagesApiResponse =
  /** status 200 Voltages list */ string[];
export type GetInfraVoltagesApiArg = void;
export type GetInfraByInfraIdApiResponse = /** status 200 The infra */ Infra;
export type GetInfraByInfraIdApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PutInfraByInfraIdApiResponse =
  /** status 200 The infra has been renamed */ Infra;
export type PutInfraByInfraIdApiArg = {
  /** An existing infra ID */
  infraId: number;
  body: {
    /** The new name to give the infra */
    name: string;
  };
};
export type PostInfraByInfraIdApiResponse =
  /** status 200 The result of the operations */ InfraObject[];
export type PostInfraByInfraIdApiArg = {
  /** An existing infra ID */
  infraId: number;
  body: Operation[];
};
export type DeleteInfraByInfraIdApiResponse = unknown;
export type DeleteInfraByInfraIdApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type GetInfraByInfraIdAttachedAndTrackIdApiResponse =
  /** status 200 All objects attached to the given track (arranged by types) */ {
    [key: string]: string[];
  };
export type GetInfraByInfraIdAttachedAndTrackIdApiArg = {
  /** An infra ID */
  infraId: number;
  /** A track section ID */
  trackId: string;
};
export type GetInfraByInfraIdAutoFixesApiResponse =
  /** status 200 The list of suggested operations */ Operation[];
export type GetInfraByInfraIdAutoFixesApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type GetInfraByInfraIdBboxApiResponse =
  /** status 200 The bbox of the infra if it contains tracks */ null | BoundingBox;
export type GetInfraByInfraIdBboxApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PostInfraByInfraIdCloneApiResponse =
  /** status 200 The new infra ID */ number;
export type PostInfraByInfraIdCloneApiArg = {
  /** An existing infra ID */
  infraId: number;
  /** The name of the new infra */
  name: string;
};
export type GetInfraByInfraIdDelimitedAreaApiResponse =
  /** status 200 The track ranges between a list entries and exits. */ {
    track_ranges: DirectionalTrackRange[];
  };
export type GetInfraByInfraIdDelimitedAreaApiArg = {
  /** An existing infra ID */
  infraId: number;
  body: {
    track_ranges: DirectionalTrackRange[];
  };
};
export type GetInfraByInfraIdErrorsApiResponse =
  /** status 200 A paginated list of errors */ PaginationStats & {
    results: {
      information: InfraError;
    }[];
  };
export type GetInfraByInfraIdErrorsApiArg = {
  /** An existing infra ID */
  infraId: number;
  page?: number;
  pageSize?: number;
  /** Whether the response should include errors or warnings */
  level?: "warnings" | "errors" | "all";
  /** The type of error to filter on */
  errorType?:
    | "duplicated_group"
    | "empty_object"
    | "invalid_group"
    | "invalid_reference"
    | "invalid_route"
    | "invalid_switch_ports"
    | "missing_route"
    | "missing_buffer_stop"
    | "node_endpoints_not_unique"
    | "object_out_of_path"
    | "odd_buffer_stop_location"
    | "out_of_range"
    | "overlapping_electrifications"
    | "overlapping_speed_sections"
    | "overlapping_switches"
    | "unknown_port_name"
    | "unused_port";
  /** Filter errors and warnings related to a given object */
  objectId?: string;
};
export type GetInfraByInfraIdLinesAndLineCodeBboxApiResponse =
  /** status 200 The BBox of the line */ BoundingBox;
export type GetInfraByInfraIdLinesAndLineCodeBboxApiArg = {
  /** An existing infra ID */
  infraId: number;
  /** A line code */
  lineCode: number;
};
export type PostInfraByInfraIdLockApiResponse = unknown;
export type PostInfraByInfraIdLockApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PostInfraByInfraIdMatchOperationalPointsApiResponse = /** status 200
Take a list of operational point references and return for each of them the
operational point that it matches on a given infrastructure.
 */ {
  related_operational_points: (null | RelatedOperationalPoint)[];
};
export type PostInfraByInfraIdMatchOperationalPointsApiArg = {
  /** An existing infra ID */
  infraId: number;
  body: {
    operational_point_references: OperationalPointReference[];
  };
};
export type PostInfraByInfraIdObjectsAndObjectTypeApiResponse =
  /** status 200 The objects indexed by their id */ {
    [key: string]: NullableInfraObject;
  };
export type PostInfraByInfraIdObjectsAndObjectTypeApiArg = {
  /** An existing infra ID */
  infraId: number;
  objectType: ObjectType;
  body: string[];
};
export type GetInfraByInfraIdObjectsAndObjectTypeIdsApiResponse =
  /** status 200 The list of objects */ {
    ids: string[];
  };
export type GetInfraByInfraIdObjectsAndObjectTypeIdsApiArg = {
  /** An existing infra ID */
  infraId: number;
  objectType: ObjectType;
};
export type PostInfraByInfraIdPathPropertiesApiResponse =
  /** status 200 Path properties */ PathProperties;
export type PostInfraByInfraIdPathPropertiesApiArg = {
  /** The infra id */
  infraId: number;
  pathPropertiesInput: PathPropertiesInput;
};
export type PostInfraByInfraIdPathfindingApiResponse =
  /** status 200 A list of shortest paths between starting and ending track locations */ PathfindingOutput[];
export type PostInfraByInfraIdPathfindingApiArg = {
  /** An existing infra ID */
  infraId: number;
  number?: number;
  infraPathfindingInput: InfraPathfindingInput;
};
export type PostInfraByInfraIdPathfindingBlocksApiResponse =
  /** status 200 Pathfinding Result */ PathfindingResult;
export type PostInfraByInfraIdPathfindingBlocksApiArg = {
  /** The infra id */
  infraId: number;
  pathfindingInput: PathfindingInput;
};
export type GetInfraByInfraIdRailjsonApiResponse =
  /** status 200 The infra in railjson format */ RailJson;
export type GetInfraByInfraIdRailjsonApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PostInfraByInfraIdRoutesNodesApiResponse =
  /** status 200 A list of route IDs along with available positions for each specified node */ {
    /** List of available positions for each node on the corresponding routes */
    available_node_positions: {
      [key: string]: string[];
    };
    /** List of route ids crossing a selection of nodes */
    routes: string[];
  };
export type PostInfraByInfraIdRoutesNodesApiArg = {
  /** An existing infra ID */
  infraId: number;
  /** A mapping node_id -> node_state | null */
  body: {
    [key: string]: string | null;
  };
};
export type GetInfraByInfraIdRoutesTrackRangesApiResponse =
  /** status 200 Foreach route, either tracks_ranges + switches found on the route, or an error */ (
    | (RoutePath & {
        type: "Computed";
      })
    | {
        type: "NotFound";
      }
    | {
        type: "CantComputePath";
      }
  )[];
export type GetInfraByInfraIdRoutesTrackRangesApiArg = {
  /** An existing infra ID */
  infraId: number;
  /** A list of comma-separated route ids */
  routes: string;
};
export type GetInfraByInfraIdRoutesAndWaypointTypeWaypointIdApiResponse =
  /** status 200 All routes that starting and ending by the given waypoint */ {
    ending: string[];
    starting: string[];
  };
export type GetInfraByInfraIdRoutesAndWaypointTypeWaypointIdApiArg = {
  /** Infra ID */
  infraId: number;
  /** Type of the waypoint */
  waypointType: "Detector" | "BufferStop";
  /** Waypoint ID */
  waypointId: string;
};
export type GetInfraByInfraIdSpeedLimitTagsApiResponse =
  /** status 200 List all speed limit tags */ string[];
export type GetInfraByInfraIdSpeedLimitTagsApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PostInfraByInfraIdSplitTrackSectionApiResponse =
  /** status 200 ID of the trackSections created */ string[];
export type PostInfraByInfraIdSplitTrackSectionApiArg = {
  /** An existing infra ID */
  infraId: number;
  trackOffset: TrackOffset;
};
export type GetInfraByInfraIdSwitchTypesApiResponse =
  /** status 200 A list of switch types */ SwitchType[];
export type GetInfraByInfraIdSwitchTypesApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type PostInfraByInfraIdUnlockApiResponse = unknown;
export type PostInfraByInfraIdUnlockApiArg = {
  /** An existing infra ID */
  infraId: number;
};
export type GetInfraByInfraIdVoltagesApiResponse =
  /** status 200 Voltages list */ string[];
export type GetInfraByInfraIdVoltagesApiArg = {
  /** An existing infra ID */
  infraId: number;
  includeRollingStockModes?: boolean;
};
export type GetLayersLayerByLayerSlugMvtAndViewSlugApiResponse =
  /** status 200 Successful Response */ {
    attribution: string;
    maxzoom: number;
    minzoom: number;
    name: string;
    promoteId: {
      [key: string]: string;
    };
    scheme: string;
    tiles: string[];
    type: string;
  };
export type GetLayersLayerByLayerSlugMvtAndViewSlugApiArg = {
  infra: number;
  layerSlug: string;
  viewSlug: string;
};
export type GetLayersTileByLayerSlugAndViewSlugZXYApiResponse =
  /** status 200  */ string;
export type GetLayersTileByLayerSlugAndViewSlugZXYApiArg = {
  infra: number;
  layerSlug: string;
  viewSlug: string;
  x: number;
  y: number;
  z: number;
};
export type PostLevelCrossingOccupancyApiResponse =
  /** status 200 Occupancy periods of the given level crossings */ {
    [key: string]: ((
      | {
          index: number;
          train_schedule_id: number;
          type: "base";
        }
      | {
          exception_id: number;
          index: number;
          train_schedule_id: number;
          type: "modified";
        }
      | {
          exception_id: number;
          train_schedule_id: number;
          type: "created";
        }
    ) & {
      duration: PositiveDuration;
      time_begin: number;
    } & {
      direction: Direction;
    })[];
  };
export type PostLevelCrossingOccupancyApiArg = {
  body: {
    electrical_profile_set_id?: number | null;
    infra_id: number;
    level_crossing_ids: Identifier[];
    timetable_id: number;
    train_ids: number[];
  };
};
export type GetLightRollingStockApiResponse =
  /** status 200  */ PaginationStats & {
    results: LightRollingStockWithLiveries[];
  };
export type GetLightRollingStockApiArg = {
  page?: number;
  pageSize?: number;
};
export type GetLightRollingStockNameByRollingStockNameApiResponse =
  /** status 200 The rolling stock with their simplified effort curves */ LightRollingStockWithLiveries;
export type GetLightRollingStockNameByRollingStockNameApiArg = {
  rollingStockName: string;
};
export type GetLightRollingStockByRollingStockIdApiResponse =
  /** status 200 The rolling stock with their simplified effort curves */ LightRollingStockWithLiveries;
export type GetLightRollingStockByRollingStockIdApiArg = {
  rollingStockId: number;
};
export type GetMacroNodesApiResponse =
  /** status 200 List of macro nodes for the requested scenario */ MacroNodeListResponse;
export type GetMacroNodesApiArg = {
  scenarioId: number;
  page?: number;
  pageSize?: number;
};
export type PostMacroNodesApiResponse =
  /** status 201 Macro nodes created */ MacroNodeBatchResponse;
export type PostMacroNodesApiArg = {
  macroNodeBatchForm: MacroNodeBatchForm;
};
export type GetMacroNodesByNodeIdApiResponse =
  /** status 200 The requested Macro node */ MacroNodeResponse;
export type GetMacroNodesByNodeIdApiArg = {
  nodeId: number;
};
export type PutMacroNodesByNodeIdApiResponse =
  /** status 200 The updated macro node */ MacroNodeResponse;
export type PutMacroNodesByNodeIdApiArg = {
  nodeId: number;
  macroNodeForm: MacroNodeForm;
};
export type DeleteMacroNodesByNodeIdApiResponse = unknown;
export type DeleteMacroNodesByNodeIdApiArg = {
  nodeId: number;
};
export type GetMacroNotesApiResponse =
  /** status 200 List of macro notes for the requested scenario */ MacroNoteListResponse;
export type GetMacroNotesApiArg = {
  scenarioId: number;
  page?: number;
  pageSize?: number;
};
export type PostMacroNotesApiResponse =
  /** status 201 Macro notes created */ MacroNoteBatchResponse;
export type PostMacroNotesApiArg = {
  macroNoteBatchForm: MacroNoteBatchForm;
};
export type GetMacroNotesByNoteIdApiResponse =
  /** status 200 The requested macro note */ MacroNoteResponse;
export type GetMacroNotesByNoteIdApiArg = {
  noteId: number;
};
export type PutMacroNotesByNoteIdApiResponse =
  /** status 200 The updated macro note */ MacroNoteResponse;
export type PutMacroNotesByNoteIdApiArg = {
  noteId: number;
  macroNoteForm: MacroNoteForm;
};
export type DeleteMacroNotesByNoteIdApiResponse = unknown;
export type DeleteMacroNotesByNoteIdApiArg = {
  noteId: number;
};
export type GetProjectsApiResponse =
  /** status 200 The list of projects */ PaginationStats & {
    results: ProjectWithStudies[];
  };
export type GetProjectsApiArg = {
  page?: number;
  pageSize?: number;
  ordering?:
    | "NameAsc"
    | "NameDesc"
    | "CreationDateAsc"
    | "CreationDateDesc"
    | "LastModifiedDesc"
    | "LastModifiedAsc";
};
export type PostProjectsApiResponse =
  /** status 201 The created project */ ProjectWithStudies;
export type PostProjectsApiArg = {
  projectCreateForm: ProjectCreateForm;
};
export type GetProjectsByProjectIdApiResponse =
  /** status 200 The requested project */ ProjectWithStudies;
export type GetProjectsByProjectIdApiArg = {
  /** The id of a project */
  projectId: number;
};
export type DeleteProjectsByProjectIdApiResponse = unknown;
export type DeleteProjectsByProjectIdApiArg = {
  /** The id of a project */
  projectId: number;
};
export type PatchProjectsByProjectIdApiResponse =
  /** status 200 The updated project */ ProjectWithStudies;
export type PatchProjectsByProjectIdApiArg = {
  /** The id of a project */
  projectId: number;
  /** The fields to update */
  projectPatchForm: ProjectPatchForm;
};
export type PostRollingStockApiResponse =
  /** status 200 The created rolling stock */ RollingStock;
export type PostRollingStockApiArg = {
  locked?: boolean;
  rollingStockForm: RollingStockForm;
};
export type GetRollingStockNameByRollingStockNameApiResponse =
  /** status 200 The requested rolling stock */ RollingStockWithLiveries;
export type GetRollingStockNameByRollingStockNameApiArg = {
  rollingStockName: string;
};
export type GetRollingStockPowerRestrictionsApiResponse =
  /** status 200 Retrieve the power restrictions list */ string[];
export type GetRollingStockPowerRestrictionsApiArg = void;
export type GetRollingStockByRollingStockIdApiResponse =
  /** status 200 The requested rolling stock */ RollingStockWithLiveries;
export type GetRollingStockByRollingStockIdApiArg = {
  rollingStockId: number;
};
export type PutRollingStockByRollingStockIdApiResponse =
  /** status 200 The created rolling stock */ RollingStockWithLiveries;
export type PutRollingStockByRollingStockIdApiArg = {
  rollingStockId: number;
  rollingStockForm: RollingStockForm;
};
export type DeleteRollingStockByRollingStockIdApiResponse = unknown;
export type DeleteRollingStockByRollingStockIdApiArg = {
  rollingStockId: number;
  /** force the deletion even if it's used */
  force?: boolean;
};
export type PostRollingStockByRollingStockIdLiveryApiResponse =
  /** status 200 The created rolling stock */ RollingStockLivery;
export type PostRollingStockByRollingStockIdLiveryApiArg = {
  rollingStockId: number;
  rollingStockLiveryCreateForm: RollingStockLiveryCreateForm;
};
export type PatchRollingStockByRollingStockIdLockedApiResponse = unknown;
export type PatchRollingStockByRollingStockIdLockedApiArg = {
  rollingStockId: number;
  rollingStockLockedUpdateForm: RollingStockLockedUpdateForm;
};
export type GetRollingStockByRollingStockIdUsageApiResponse =
  /** status 200 A list of the associated scenarios and their respective studies and projects. */ ScenarioReference[];
export type GetRollingStockByRollingStockIdUsageApiArg = {
  rollingStockId: number;
};
export type PostRoundTripsApiResponse = unknown;
export type PostRoundTripsApiArg = {
  roundTrips: RoundTrips;
};
export type PostRoundTripsDeleteApiResponse = unknown;
export type PostRoundTripsDeleteApiArg = {
  /** IDs of train schedules to remove from round trips or one-way. */
  body: number[];
};
export type GetScenariosApiResponse =
  /** status 200 A paginated list of scenarios */ PaginationStats & {
    results: ScenarioWithDetails[];
  };
export type GetScenariosApiArg = {
  studyId: number;
  page?: number;
  pageSize?: number;
  ordering?:
    | "NameAsc"
    | "NameDesc"
    | "CreationDateAsc"
    | "CreationDateDesc"
    | "LastModifiedDesc"
    | "LastModifiedAsc";
};
export type PostScenariosApiResponse =
  /** status 201 The created scenario */ ScenarioWithDetails;
export type PostScenariosApiArg = {
  scenarioCreateForm: ScenarioCreateForm;
};
export type GetScenariosByScenarioIdApiResponse =
  /** status 200 The requested scenario */ ScenarioResponse;
export type GetScenariosByScenarioIdApiArg = {
  scenarioId: number;
};
export type DeleteScenariosByScenarioIdApiResponse = unknown;
export type DeleteScenariosByScenarioIdApiArg = {
  scenarioId: number;
};
export type PatchScenariosByScenarioIdApiResponse =
  /** status 200 The scenario was updated successfully */ ScenarioWithDetails;
export type PatchScenariosByScenarioIdApiArg = {
  scenarioId: number;
  scenarioPatchForm: ScenarioPatchForm;
};
export type GetScenariosByScenarioIdEventsApiResponse = unknown;
export type GetScenariosByScenarioIdEventsApiArg = {
  scenarioId: number;
};
export type PostScenariosByScenarioIdMatchMacroNodesApiResponse =
  /** status 200 The macro node matching each operational point reference */ {
    related_operational_points: (null | MacroNodeResponse)[];
  };
export type PostScenariosByScenarioIdMatchMacroNodesApiArg = {
  scenarioId: number;
  body: {
    operational_point_references: OperationalPointReference[];
  };
};
export type PostSearchApiResponse =
  /** status 200 The search results */ SearchResultItem[];
export type PostSearchApiArg = {
  page?: number;
  pageSize?: number;
  searchPayload: SearchPayload;
};
export type PostSearchJourneysApiResponse =
  /** status 200 A list of journey proposals that match the input search query */ JourneyProposals;
export type PostSearchJourneysApiArg = {
  journeySearchQuery: JourneySearchQuery;
};
export type GetSearchJourneysSearchEnvironmentApiResponse =
  /** status 200 The most recent search journey environment */ SearchJourneyEnvironmentResponse;
export type GetSearchJourneysSearchEnvironmentApiArg = void;
export type PostSimilarTrainsApiResponse =
  /** status 200 A combination of reference train identifiers similar to the provided train */ {
    similar_trains: {
      begin: string;
      end: string;
      /** `train` is `None` if no similar train
        was found for the segment; otherwise, it is `Some`. */
      train?: null | {
        start_time: string;
        train_name: string;
      };
    }[];
  };
export type PostSimilarTrainsApiArg = {
  body: {
    rolling_stock: {
      name?: string | null;
      speed_limit_tag?: string | null;
    };
    waypoints: SimilarTrainWaypoint[];
  };
};
export type GetSpritesSignalingSystemsApiResponse =
  /** status 200 List of supported signaling systems */ string[];
export type GetSpritesSignalingSystemsApiArg = void;
export type GetStdcmDebugDataByTraceIdApiResponse = /** status 200  */ {
  failure?: null | SimDebugFailureReport;
  simulation_data?: null | SimDebugData;
};
export type GetStdcmDebugDataByTraceIdApiArg = {
  /** OpenTelemetry trace ID of the STDCM request */
  traceId: string;
};
export type GetStdcmSearchEnvironmentApiResponse =
  /** status 200  */ StdcmSearchEnvironmentResponse;
export type GetStdcmSearchEnvironmentApiArg = void;
export type PostStdcmSearchEnvironmentApiResponse =
  /** status 201  */ StdcmSearchEnvironment;
export type PostStdcmSearchEnvironmentApiArg = {
  stdcmSearchEnvironmentCreateForm: StdcmSearchEnvironmentCreateForm;
};
export type GetStdcmSearchEnvironmentListApiResponse =
  /** status 200 The paginated list of all existing stdcm search environments */ PaginationStats & {
    results: StdcmSearchEnvironmentResponse[];
  };
export type GetStdcmSearchEnvironmentListApiArg = {
  page?: number;
  pageSize?: number;
};
export type DeleteStdcmSearchEnvironmentByEnvIdApiResponse = unknown;
export type DeleteStdcmSearchEnvironmentByEnvIdApiArg = {
  /** An stdcm search environment ID */
  envId: number;
};
export type GetStdcmRequestsApiResponse =
  /** status 200 List of stdcm requests */ ListStdcmRequestResponse;
export type GetStdcmRequestsApiArg = {
  by?: "group" | "user";
  after?: string;
  limit?: number;
};
export type PostStdcmRequestsApiResponse =
  /** status 201 Stdcm request */ StdcmRequest;
export type PostStdcmRequestsApiArg = {
  stdcmRequestForm: StdcmRequestForm;
};
export type DeleteStdcmRequestsByIdApiResponse = unknown;
export type DeleteStdcmRequestsByIdApiArg = {
  id: number;
};
export type GetStudiesApiResponse =
  /** status 200 The list of studies */ PaginationStats & {
    results: StudyWithScenarios[];
  };
export type GetStudiesApiArg = {
  projectId: number;
  page?: number;
  pageSize?: number;
  ordering?:
    | "NameAsc"
    | "NameDesc"
    | "CreationDateAsc"
    | "CreationDateDesc"
    | "LastModifiedDesc"
    | "LastModifiedAsc";
};
export type PostStudiesApiResponse =
  /** status 201 The created study */ StudyWithScenarios;
export type PostStudiesApiArg = {
  studyCreateForm: StudyCreateForm;
};
export type GetStudiesByStudyIdApiResponse =
  /** status 200 The requested study */ StudyResponse;
export type GetStudiesByStudyIdApiArg = {
  studyId: number;
};
export type DeleteStudiesByStudyIdApiResponse = unknown;
export type DeleteStudiesByStudyIdApiArg = {
  studyId: number;
};
export type PatchStudiesByStudyIdApiResponse =
  /** status 200 The updated study */ StudyWithScenarios;
export type PatchStudiesByStudyIdApiArg = {
  studyId: number;
  /** The fields to update */
  studyPatchForm: StudyPatchForm;
};
export type GetSubCategoryApiResponse =
  /** status 200 The list of sub categories */ SubCategoryPage;
export type GetSubCategoryApiArg = {
  page?: number;
  pageSize?: number;
};
export type PostSubCategoryApiResponse =
  /** status 200 Create sub categories */ SubCategory[];
export type PostSubCategoryApiArg = {
  body: SubCategory[];
};
export type DeleteSubCategoryByCodeApiResponse = unknown;
export type DeleteSubCategoryByCodeApiArg = {
  code: string;
};
export type PostTemporarySpeedLimitGroupApiResponse =
  /** status 201 The id of the created temporary speed limit group. */ {
    group_id: number;
  };
export type PostTemporarySpeedLimitGroupApiArg = {
  body: {
    speed_limit_group_name: string;
    speed_limits: {
      end_date_time: string;
      obj_id: string;
      speed_limit: number;
      start_date_time: string;
      track_ranges: DirectionalTrackRange[];
    }[];
  };
};
export type GetTimetableApiResponse =
  /** status 200 List of timetables */ ListTimetablesResponse;
export type GetTimetableApiArg = {
  type?: TimetableType;
  isTrainScheduleSet?: boolean;
  catalogEntryId?: number;
  published?: boolean;
  page?: number;
  pageSize?: number;
};
export type PostTimetableApiResponse =
  /** status 201 The created timetable */ TimetableResult;
export type PostTimetableApiArg = {
  timetableForm: TimetableForm;
};
export type GetTimetableByIdApiResponse =
  /** status 200 The timetable with its inner timetables */ TimetableResponse;
export type GetTimetableByIdApiArg = {
  /** A timetable ID */
  id: number;
};
export type DeleteTimetableByIdApiResponse = unknown;
export type DeleteTimetableByIdApiArg = {
  /** A timetable ID */
  id: number;
};
export type PatchTimetableByIdApiResponse =
  /** status 200 The updated timetable */ TimetableResult;
export type PatchTimetableByIdApiArg = {
  /** A timetable ID */
  id: number;
  timetablePatchForm: TimetablePatchForm;
};
export type GetTimetableByIdConflictsApiResponse =
  /** status 200 List of conflicts */ Conflict[];
export type GetTimetableByIdConflictsApiArg = {
  /** A timetable ID */
  id: number;
  infraId: number;
  electricalProfileSetId?: number;
};
export type PutTimetableByIdInnersApiResponse = unknown;
export type PutTimetableByIdInnersApiArg = {
  /** A timetable ID */
  id: number;
  body: {
    inner_timetable_ids: number[];
  };
};
export type PostTimetableByIdPathStepsLocalTrackNamesApiResponse =
  /** status 200 For each requested operational point reference, returns under its client-provided key the set of local track names found in the timetable's train schedules path step inputs */ {
    [key: string]: string[];
  };
export type PostTimetableByIdPathStepsLocalTrackNamesApiArg = {
  /** A timetable ID */
  id: number;
  /** The list of operational point references to match */
  body: {
    infra_id: number;
    /** A list of key/operational point reference pairs for which local track names should be retrieved from the timetable train schedules paths. The key is an arbitrary string chosen by the client, that will be used in the response to return the corresponding local track names set. */
    operational_point_references: {
      [key: string]: OperationalPointReference;
    };
  };
};
export type GetTimetableByIdRequirementsApiResponse =
  /** status 200 The paginated list of timetable requirements */ PaginationStats & {
    results: CoreTrainRequirementsById[];
  };
export type GetTimetableByIdRequirementsApiArg = {
  /** A timetable ID */
  id: number;
  page?: number;
  pageSize?: number;
  infraId: number;
  electricalProfileSetId?: number;
};
export type GetTimetableByIdRoundTripsApiResponse =
  /** status 200 The paginated list of round trips / one-ways */ PaginationStats & {
    results: RoundTrips;
  };
export type GetTimetableByIdRoundTripsApiArg = {
  /** A timetable ID */
  id: number;
  page?: number;
  pageSize?: number;
};
export type PostTimetableByIdStdcmApiResponse =
  /** status 200 The simulation result */
    | {
        data: StdcmProgressionEvent;
        event: "ongoing";
      }
    | {
        data: StdcmResponse;
        event: "completed";
      };
export type PostTimetableByIdStdcmApiArg = {
  /** timetable_id */
  id: number;
  /** The infra id */
  infra: number;
  /** Whether this request is a fallback, sent after an initial request failed to find a path */
  "x-osrd-stdcm-fallback"?: boolean;
  body: {
    /** Set of authorized track section ids, empty means no restriction */
    allowed_track_sections?: string[];
    comfort: Comfort;
    consist_schedule: ConsistSchedule;
    electrical_profile_set_id?: number | null;
    /** List of operational points where stop is mandatory */
    forced_op_stops?: OperationalPointStop[];
    /** Can be a percentage `X%`, a time in minutes per 100 kilometer `Xmin/100km` */
    margin?: string | null;
    /** By how long we can shift the departure time in milliseconds
        Deprecated, first step data should be used instead */
    maximum_departure_delay?: number | null;
    /** Specifies how long the total run time can be in milliseconds
        Deprecated, first step data should be used instead */
    maximum_run_time?: number | null;
    /** Deprecated, first step arrival time should be used instead */
    start_time?: string | null;
    steps: StdcmPathfindingItem[];
    temporary_speed_limit_group_id?: number | null;
    /** Margin after the train passage in milliseconds
        
        Enforces that the path used by the train should be free and
        available at least that many milliseconds after its passage. */
    time_gap_after?: number;
    /** Margin before the train passage in seconds
        
        Enforces that the path used by the train should be free and
        available at least that many milliseconds before its passage. */
    time_gap_before?: number;
    work_schedule_group_id?: number | null;
  };
};
export type PostTimetableByIdTrainScheduleExceptionApiResponse =
  /** status 200 The train schedule exception has been created */ TrainScheduleException;
export type PostTimetableByIdTrainScheduleExceptionApiArg = {
  /** A timetable ID */
  id: number;
  body: {
    change_groups: TrainScheduleExceptionChangeGroups;
    disabled: boolean;
    occurrence_index?: number | null;
    train_schedule_id: number;
  };
};
export type PostTimetableByIdTrainScheduleLinkingsApiResponse =
  /** status 201 Linkings created */ {
    id: number;
    source: LinkingOccurrenceId;
    target: LinkingOccurrenceId;
  }[];
export type PostTimetableByIdTrainScheduleLinkingsApiArg = {
  /** A timetable ID */
  id: number;
  body: LinkingCreateForm[];
};
export type GetTimetableByIdTrainScheduleSetsApiResponse =
  /** status 200 list of train_schedule_sets linked to a timetable */ {
    catalog_entry_id?: number | null;
    description: string;
    id: number;
    name?: string | null;
    published: boolean;
    timetable_id: number;
    type: TimetableType;
  }[];
export type GetTimetableByIdTrainScheduleSetsApiArg = {
  /** A timetable ID */
  id: number;
};
export type PostTimetableByIdTrainScheduleSetsApiResponse = unknown;
export type PostTimetableByIdTrainScheduleSetsApiArg = {
  /** A timetable ID */
  id: number;
  body: {
    train_schedule_set_ids: number[];
  };
};
export type GetTimetableByIdTrainSchedulesApiResponse =
  /** status 200 Timetable with train schedule ids */ PaginationStats & {
    results: TrainScheduleResponse[];
  };
export type GetTimetableByIdTrainSchedulesApiArg = {
  /** A timetable ID */
  id: number;
  page?: number;
  pageSize?: number;
};
export type PostTimetableByIdTrainSchedulesApiResponse =
  /** status 201 The created train schedules */ TrainScheduleResponse[];
export type PostTimetableByIdTrainSchedulesApiArg = {
  /** A timetable ID */
  id: number;
  body: TrainSchedule[];
};
export type GetTimetableByIdTrainSchedulesAndTrainScheduleIdApiResponse =
  /** status 200 Train schedule */ TrainScheduleResponse;
export type GetTimetableByIdTrainSchedulesAndTrainScheduleIdApiArg = {
  /** A timetable ID */
  id: number;
  trainScheduleId: number;
};
export type GetTowedRollingStockApiResponse =
  /** status 200  */ PaginationStats & {
    results: TowedRollingStock[];
  };
export type GetTowedRollingStockApiArg = {
  page?: number;
  pageSize?: number;
};
export type PostTowedRollingStockApiResponse =
  /** status 200 The created towed rolling stock */ TowedRollingStock;
export type PostTowedRollingStockApiArg = {
  locked?: boolean;
  towedRollingStockForm: TowedRollingStockForm;
};
export type GetTowedRollingStockByTowedRollingStockIdApiResponse =
  /** status 200 The requested towed rolling stock */ TowedRollingStock;
export type GetTowedRollingStockByTowedRollingStockIdApiArg = {
  towedRollingStockId: number;
};
export type PutTowedRollingStockByTowedRollingStockIdApiResponse =
  /** status 200 The modified towed rolling stock */ TowedRollingStock;
export type PutTowedRollingStockByTowedRollingStockIdApiArg = {
  towedRollingStockId: number;
  towedRollingStockForm: TowedRollingStockForm;
};
export type PatchTowedRollingStockByTowedRollingStockIdLockedApiResponse =
  unknown;
export type PatchTowedRollingStockByTowedRollingStockIdLockedApiArg = {
  towedRollingStockId: number;
  towedRollingStockLockedForm: TowedRollingStockLockedForm;
};
export type PutTrainScheduleExceptionByIdApiResponse = unknown;
export type PutTrainScheduleExceptionByIdApiArg = {
  /** An exception ID */
  id: number;
  body: {
    change_groups: TrainScheduleExceptionChangeGroups;
    disabled: boolean;
    occurrence_index?: number | null;
    train_schedule_id: number;
  };
};
export type PostTrainScheduleExceptionsDeleteApiResponse = unknown;
export type PostTrainScheduleExceptionsDeleteApiArg = {
  /** A set of train schedule exception IDs */
  body: {
    ids: number[];
  };
};
export type GetTrainScheduleSetsApiResponse =
  /** status 200 list of train schedule sets */ (TrainScheduleSet & {
    train_schedule_count: number;
  })[];
export type GetTrainScheduleSetsApiArg = {
  catalogEntryId?: number;
  published?: boolean;
  type?: TimetableType;
};
export type PostTrainScheduleSetsApiResponse =
  /** status 201 Train schedule set */ TrainScheduleSetResponse;
export type PostTrainScheduleSetsApiArg = {
  trainScheduleSetForm: TrainScheduleSetForm;
};
export type GetTrainScheduleSetsByIdApiResponse =
  /** status 200 Train schedule set */ TrainScheduleSetResponse;
export type GetTrainScheduleSetsByIdApiArg = {
  /** A train schedule set ID */
  id: number;
};
export type PutTrainScheduleSetsByIdApiResponse =
  /** status 200 Train schedule set */ TrainScheduleSetResponse;
export type PutTrainScheduleSetsByIdApiArg = {
  /** A train schedule set ID */
  id: number;
  trainScheduleSetUpdateForm: TrainScheduleSetUpdateForm;
};
export type DeleteTrainScheduleSetsByIdApiResponse = unknown;
export type DeleteTrainScheduleSetsByIdApiArg = {
  /** A train schedule set ID */
  id: number;
};
export type GetTrainScheduleSetsByIdTrainSchedulesApiResponse =
  /** status 200 The train schedules */ TrainScheduleResponse[];
export type GetTrainScheduleSetsByIdTrainSchedulesApiArg = {
  /** A train schedule set ID */
  id: number;
};
export type PostTrainScheduleSetsByIdTrainSchedulesApiResponse =
  /** status 201 The created train schedules */ TrainScheduleResponse[];
export type PostTrainScheduleSetsByIdTrainSchedulesApiArg = {
  /** A train schedule set ID */
  id: number;
  body: TrainSchedule[];
};
export type DeleteTrainSchedulesApiResponse = unknown;
export type DeleteTrainSchedulesApiArg = {
  body: {
    ids: number[];
  };
};
export type PostTrainSchedulesLinkingsApiResponse =
  /** status 200 The linkings for a given timetable and given train schedules. */ {
    id: number;
    source: LinkingOccurrenceId;
    target: LinkingOccurrenceId;
  }[];
export type PostTrainSchedulesLinkingsApiArg = {
  body: {
    timetable_id: number;
    train_schedules: number[];
  };
};
export type PostTrainSchedulesLinkingsDeleteApiResponse = unknown;
export type PostTrainSchedulesLinkingsDeleteApiArg = {
  body: number[];
};
export type PatchTrainSchedulesMoveApiResponse = unknown;
export type PatchTrainSchedulesMoveApiArg = {
  body: {
    train_schedule_ids: number[];
    train_schedule_set_id: number;
  };
};
export type PostTrainSchedulesOccupancyBlocksApiResponse = /** status 200  */ {
  [key: string]: OccupancyBlocksTrainScheduleResult;
};
export type PostTrainSchedulesOccupancyBlocksApiArg = {
  occupancyBlockForm: OccupancyBlockForm;
};
export type PostTrainSchedulesProjectPathApiResponse =
  /** status 200 Project Path Output */ {
    [key: string]: ProjectPathTrainScheduleResult;
  };
export type PostTrainSchedulesProjectPathApiArg = {
  projectPathForm: ProjectPathForm;
};
export type PostTrainSchedulesProjectPathOpApiResponse =
  /** status 200 Project train schedules on a list of operational points. */ {
    [key: string]: ProjectPathTrainScheduleResult;
  };
export type PostTrainSchedulesProjectPathOpApiArg = {
  body: {
    electrical_profile_set_id?: number | null;
    infra_id: number;
    /** Distances between operational points in mm */
    operational_points_distances: number[];
    operational_points_refs: (
      | {
          /** The object id of an operational point */
          operational_point: string;
          type: "id";
        }
      | {
          country_code: string;
          /** The operational point main code */
          main_code: string;
          /** An optional secondary code to identify a more specific location */
          secondary_code?: null | string;
          type: "domestic";
        }
      | {
          /** An optional secondary code to identify a more specific location */
          secondary_code?: null | string;
          type: "uic";
          /** The [UIC](https://en.wikipedia.org/wiki/List_of_UIC_country_codes) code of an operational point */
          uic: number;
        }
    )[];
    train_ids: number[];
    use_simulation: boolean;
  };
};
export type PostTrainSchedulesSimulationSummaryApiResponse =
  /** status 200 Associate each train schedule id with its simulation summaries */ {
    [key: string]: TrainScheduleSimulationSummaryResult;
  };
export type PostTrainSchedulesSimulationSummaryApiArg = {
  body: {
    electrical_profile_set_id?: number | null;
    ids: number[];
    infra_id: number;
  };
};
export type PostTrainSchedulesTrackOccupancyApiResponse =
  /** status 200 Track section occupancy periods for train schedules */ {
    /** Local track name. Unset if trains occupy the operational point but the specific track is unknown. */
    local_track_name?: null | string;
    trains: ((
      | {
          index: number;
          train_schedule_id: number;
          type: "base";
        }
      | {
          exception_id: number;
          index: number;
          train_schedule_id: number;
          type: "modified";
        }
      | {
          exception_id: number;
          train_schedule_id: number;
          type: "created";
        }
    ) & {
      duration: PositiveDuration;
      time_begin: number;
    } & {
      path_item_relative_location: PathItemRelativeLocation;
    })[];
  }[];
export type PostTrainSchedulesTrackOccupancyApiArg = {
  body: {
    electrical_profile_set_id?: number | null;
    infra_id: number;
    operational_point_reference: OperationalPointReference;
    train_schedule_ids: number[];
    use_simulation: boolean;
  };
};
export type GetTrainSchedulesByIdApiResponse =
  /** status 200 The requested train schedule */ TrainScheduleResponse;
export type GetTrainSchedulesByIdApiArg = {
  id: number;
};
export type PutTrainSchedulesByIdApiResponse = unknown;
export type PutTrainSchedulesByIdApiArg = {
  id: number;
  trainSchedule: TrainSchedule;
};
export type GetTrainSchedulesByIdEtcsBrakingCurvesApiResponse =
  /** status 200 ETCS Braking Curves Output */ CoreEtcsBrakingCurvesResponse;
export type GetTrainSchedulesByIdEtcsBrakingCurvesApiArg = {
  id: number;
  infraId: number;
  electricalProfileSetId?: number;
  exceptionId?: number;
};
export type GetTrainSchedulesByIdPathApiResponse =
  /** status 200 The path */ PathfindingResult;
export type GetTrainSchedulesByIdPathApiArg = {
  id: number;
  infraId: number;
  exceptionId?: number;
  /** Index of the first path item of the portion to include. Defaults to the path’s first item. */
  beginIndex?: number;
  /** Index of the last path item of the portion to include. Defaults to the path’s last item. */
  endIndex?: number;
};
export type GetTrainSchedulesByIdSimulationApiResponse =
  /** status 200 Simulation Output */ SimulationResponse;
export type GetTrainSchedulesByIdSimulationApiArg = {
  id: number;
  infraId: number;
  electricalProfileSetId?: number;
  exceptionId?: number;
};
export type GetVersionApiResponse =
  /** status 200 Return the service version */ Version;
export type GetVersionApiArg = void;
export type PostWorkSchedulesApiResponse =
  /** status 201 The id of the created work schedule group */ {
    work_schedule_group_id: number;
  };
export type PostWorkSchedulesApiArg = {
  body: {
    work_schedule_group_name: string;
    work_schedules: WorkScheduleItemForm[];
  };
};
export type GetWorkSchedulesGroupApiResponse =
  /** status 200 The existing work schedule group ids */ number[];
export type GetWorkSchedulesGroupApiArg = void;
export type PostWorkSchedulesGroupApiResponse =
  /** status 200 The id of the created work schedule group */ {
    work_schedule_group_id: number;
  };
export type PostWorkSchedulesGroupApiArg = {
  body: {
    work_schedule_group_name?: string | null;
  };
};
export type GetWorkSchedulesGroupByIdApiResponse =
  /** status 200 The work schedules in the group */ PaginationStats & {
    results: WorkSchedule[];
  };
export type GetWorkSchedulesGroupByIdApiArg = {
  page?: number;
  pageSize?: number;
  /** A work schedule group ID */
  id: number;
};
export type PutWorkSchedulesGroupByIdApiResponse =
  /** status 200 The work schedules have been created */ WorkSchedule[];
export type PutWorkSchedulesGroupByIdApiArg = {
  /** A work schedule group ID */
  id: number;
  body: WorkScheduleItemForm[];
};
export type DeleteWorkSchedulesGroupByIdApiResponse = unknown;
export type DeleteWorkSchedulesGroupByIdApiArg = {
  /** A work schedule group ID */
  id: number;
};
export type PostWorkSchedulesProjectPathApiResponse =
  /** status 200 Returns a list of work schedules whose track ranges intersect the given path */ {
    /** The date and time when the work schedule ends. */
    end_date_time: string;
    /** a list of intervals `(a, b)` that represent the projections of the work schedule track ranges:
    - `a` is the distance from the beginning of the path to the beginning of the track range
    - `b` is the distance from the beginning of the path to the end of the track range */
    path_position_ranges: Intersection[];
    /** The date and time when the work schedule takes effect. */
    start_date_time: string;
    /** The type of the work schedule. */
    type: "CATENARY" | "TRACK";
  }[];
export type PostWorkSchedulesProjectPathApiArg = {
  body: {
    path_track_ranges: CoreTrackRange[];
    work_schedule_group_id: number;
  };
};
export type PostWorkerLoadApiResponse =
  /** status 200 The worker status */ WorkerStatus;
export type PostWorkerLoadApiArg = {
  body: {
    /** The infra id of the worker to load */
    infra_id: number;
    /** The timetable id to load, if any */
    timetable_id?: number | null;
  };
};
export type EditoastMiddlewareUnauthenticated = {
  context: object;
  message: string;
  status: 401;
  type: "editoast:middleware:unauthenticated";
};
export type EditoastMiddlewareForbiddenImpersonation = {
  context: object;
  message: string;
  status: 403;
  type: "editoast:middleware:forbidden_impersonation";
};
export type EditoastFileNotFound = {
  context: {
    file: string;
  };
  message: string;
  status: 404;
  type: "editoast:file_not_found";
};
export type EditoastMiddlewareImpersonatedUserNotFound = {
  context: {
    identity: string;
  };
  message: string;
  status: 404;
  type: "editoast:middleware:impersonated_user_not_found";
};
export type EditoastDatabaseInternal = {
  context: object;
  message: string;
  status: 500;
  type: "editoast:database:internal";
};
export type EditoastOpenfga = {
  context: object;
  message: string;
  status: 500;
  type: "editoast:openfga";
};
export type EditoastDatabaseUnavailable = {
  context: object;
  message: string;
  status: 503;
  type: "editoast:database:unavailable";
};
export type StandardGrant = "RESTRICTED_READER" | "READER" | "WRITER" | "OWNER";
export type ResourceType = "infra" | "rolling_stock" | "project";
export type GrantBody = {
  grant: StandardGrant;
  resource_id: number;
  resource_type: ResourceType;
  subject_id: number;
};
export type RevokeBody = {
  resource_id: number;
  resource_type: ResourceType;
  subject_id: number;
};
export type Role = "Admin" | "Stdcm" | "OperationalStudies";
export type EditoastGroupNotFound = {
  context: {
    group_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:group:not_found";
};
export type StandardPrivilege =
  | "can_restricted_read"
  | "can_share_restricted_read"
  | "can_read"
  | "can_share_read"
  | "can_write"
  | "can_share_write"
  | "can_delete"
  | "can_share_ownership"
  | "can_revoke"
  | "has_access";
export type EditoastCreateUserIdentityAlreadyExists = {
  context: object;
  message: string;
  status: 409;
  type: "editoast:create_user:identity_already_exists";
};
export type EditoastCreateUserNoIdentityProvided = {
  context: object;
  message: string;
  status: 422;
  type: "editoast:create_user:no_identity_provided";
};
export type EditoastUserNotFound = {
  context: {
    user_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:user:not_found";
};
export type EditoastUpdateUserIdentityAlreadyExists = {
  context: object;
  message: string;
  status: 409;
  type: "editoast:update_user:identity_already_exists";
};
export type EditoastUpdateUserNoIdentityProvided = {
  context: object;
  message: string;
  status: 422;
  type: "editoast:update_user:no_identity_provided";
};
export type SubjectType = "User" | "Group";
export type PaginationStats = {
  /** The total number of items */
  count: number;
  /** The current page number */
  current: number;
  /** The next page number, if any */
  next: number | null;
  /** The total number of pages */
  page_count: number;
  /** The number of items per page */
  page_size: number;
  /** The previous page number, if any */
  previous: number | null;
};
export type CatalogEntry = {
  id: number;
  name?: string | null;
};
export type CatalogEntryForm = {
  name?: string | null;
};
export type EditoastCatalogEntryNotFound = {
  context: {
    catalog_entry_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:catalog_entry:not_found";
};
export type NewDocumentResponse = {
  document_key: number;
};
export type EditoastDocumentNotFound = {
  context: {
    document_key: number;
  };
  message: string;
  status: 404;
  type: "editoast:document:not_found";
};
export type LightElectricalProfileSet = {
  id: number;
  name: string;
};
export type LevelValues = string[];
export type TrackRange = {
  begin: number;
  end: number;
  track: string;
};
export type ElectricalProfile = {
  power_class: string;
  track_ranges: TrackRange[];
  value: string;
};
export type ElectricalProfileSetData = {
  level_order: {
    [key: string]: LevelValues;
  };
  levels: ElectricalProfile[];
};
export type ElectricalProfileSet = {
  data: ElectricalProfileSetData;
  id: number;
  name: string;
};
export type EditoastElectricalProfilesNotFound = {
  context: {
    electrical_profile_set_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:electrical_profiles:not_found";
};
export type Infra = {
  created: string;
  generated_version: number | null;
  id: number;
  locked: boolean;
  modified: string;
  name: string;
  railjson_version: string;
  version: number;
};
export type BufferStopSncfExtension = {
  kp: string;
};
export type BufferStopExtension = {
  sncf?: null | BufferStopSncfExtension;
};
export type BufferStop = {
  extensions?: BufferStopExtension;
  id: string;
  position: number;
  track: string;
  [key: string]: unknown;
};
export type DetectorSncfExtension = {
  kp: string;
};
export type DetectorExtension = {
  sncf: DetectorSncfExtension;
};
export type Detector = {
  extensions?: DetectorExtension;
  id: string;
  position: number;
  track: string;
  [key: string]: unknown;
};
export type ApplicableDirections = "START_TO_STOP" | "STOP_TO_START" | "BOTH";
export type ApplicableDirectionsTrackRange = {
  applicable_directions: ApplicableDirections;
  begin: number;
  end: number;
  track: string;
};
export type Electrification = {
  id: string;
  track_ranges: ApplicableDirectionsTrackRange[];
  voltage: string;
  [key: string]: unknown;
};
export type SwitchPortConnection = {
  dst: string;
  src: string;
};
export type SwitchType = {
  groups: {
    [key: string]: SwitchPortConnection[];
  };
  id: string;
  ports: string[];
  [key: string]: unknown;
};
export type LevelCrossingPart = {
  /** Offset in mm of the downstream pedal from the main position (downstream refers to the START_TO_STOP direction of the track) */
  pedal_downstream: number;
  /** Offset in mm of the upstream pedal from the main position (upstream refers to the START_TO_STOP direction of the track) */
  pedal_upstream: number;
  position: number;
  track: string;
};
export type LevelCrossing = {
  id: string;
  name: string;
  parts: LevelCrossingPart[];
  /** Short zone length in mm */
  short_zone_length: number;
  [key: string]: unknown;
};
export type Direction = "START_TO_STOP" | "STOP_TO_START";
export type DirectionalTrackRange = {
  begin: number;
  direction: Direction;
  end: number;
  track: string;
};
export type Side = "LEFT" | "RIGHT" | "CENTER";
export type Sign = {
  direction: Direction;
  kp: string;
  position: number;
  side: Side;
  track: string;
  type: string;
  value: string;
};
export type NeutralSectionNeutralSncfExtension = {
  announcement: Sign[];
  end: Sign[];
  exe: Sign;
  rev: Sign[];
};
export type NeutralSectionExtensions = {
  neutral_sncf?: null | NeutralSectionNeutralSncfExtension;
};
export type NeutralSection = {
  announcement_track_ranges: DirectionalTrackRange[];
  extensions?: NeutralSectionExtensions;
  id: string;
  lower_pantograph: boolean;
  track_ranges: DirectionalTrackRange[];
  [key: string]: unknown;
};
export type OperationalPointPartSncfExtension = {
  kp: string;
};
export type OperationalPointPartExtension = {
  sncf?: null | OperationalPointPartSncfExtension;
};
export type NonBlankString = string;
export type OperationalPointPart = {
  extensions?: OperationalPointPartExtension;
  local_track_name: NonBlankString;
  /** Offset on the track section, in m */
  position: number;
  track: string;
};
export type OperationalPoint = {
  country_code: string;
  id: string;
  is_passenger_station: boolean;
  main_code: string;
  name: string;
  parts: OperationalPointPart[];
  /** Primary Location Code : https://rne.eu/it/products/ccs/crd/ */
  plc?: null | string;
  secondary_code?: null | NonBlankString;
  secondary_name?: null | string;
  uic?: number | null;
  weight?: number | null;
  [key: string]: unknown;
};
export type Waypoint =
  | {
      id: string;
      type: "BufferStop";
    }
  | {
      id: string;
      type: "Detector";
    };
export type Route = {
  entry_point: Waypoint;
  entry_point_direction: Direction;
  exit_point: Waypoint;
  id: string;
  release_detectors: string[];
  switches_directions: {
    [key: string]: string;
  };
  [key: string]: unknown;
};
export type SignalSncfExtension = {
  kp: string;
  label: string;
  side?: Side;
};
export type SignalExtensions = {
  sncf?: null | SignalSncfExtension;
};
export type Signal = {
  direction: Direction;
  extensions?: SignalExtensions;
  id: string;
  logical_signals?: {
    conditional_parameters: {
      on_route: string;
      parameters: {
        [key: string]: string;
      };
    }[];
    default_parameters: {
      [key: string]: string;
    };
    next_signaling_systems: string[];
    settings: {
      [key: string]: string;
    };
    signaling_system: string;
  }[];
  position: number;
  sight_distance: number;
  track: string;
  [key: string]: unknown;
};
export type SpeedSectionPslSncfExtension = {
  announcement: Sign[];
  r: Sign[];
  z: Sign;
};
export type SpeedSectionExtensions = {
  psl_sncf?: null | SpeedSectionPslSncfExtension;
};
export type SpeedSection = {
  extensions?: SpeedSectionExtensions;
  id: string;
  on_routes?: string[] | null;
  speed_limit?: null | number;
  speed_limit_by_tag: {
    [key: string]: number;
  };
  track_ranges: ApplicableDirectionsTrackRange[];
  [key: string]: unknown;
};
export type SwitchSncfExtension = {
  label: string;
};
export type SwitchExtensions = {
  sncf?: null | SwitchSncfExtension;
};
export type Endpoint = "BEGIN" | "END";
export type TrackEndpoint = {
  endpoint: Endpoint;
  track: string;
};
export type Switch = {
  extensions?: SwitchExtensions;
  group_change_delay: number;
  id: string;
  ports: {
    [key: string]: TrackEndpoint;
  };
  switch_type: string;
  [key: string]: unknown;
};
export type Curve = {
  begin: number;
  end: number;
  radius: number;
};
export type TrackSectionSncfExtension = {
  line_code: number;
  line_name: string;
  track_name: string;
  track_number: number;
};
export type TrackSectionExtensions = {
  sncf?: null | TrackSectionSncfExtension;
  source?: null | {
    id: string;
    name: string;
  };
};
export type GeoJsonPointValue = number[];
export type GeoJsonLineStringValue = GeoJsonPointValue[];
export type GeoJsonLineString = {
  coordinates: GeoJsonLineStringValue;
  type: "LineString";
};
export type LoadingGaugeType =
  | "G1"
  | "G2"
  | "GA"
  | "GB"
  | "GB1"
  | "GC"
  | "FR3.3"
  | "FR3.3/GB/G2"
  | "GLOTT";
export type LoadingGaugeLimit = {
  begin: number;
  category: LoadingGaugeType;
  end: number;
};
export type Slope = {
  begin: number;
  end: number;
  gradient: number;
};
export type TrackSection = {
  curves: Curve[];
  extensions?: TrackSectionExtensions;
  geo: GeoJsonLineString;
  id: string;
  length: number;
  loading_gauge_limits?: LoadingGaugeLimit[];
  slopes: Slope[];
  [key: string]: unknown;
};
export type RailJson = {
  /** `BufferStops` are obstacles designed to prevent trains from sliding off dead ends. */
  buffer_stops: BufferStop[];
  /** `Detector` is a device that identifies the presence of a train in a TVD section (Track Vacancy Detection section), indicating when a track area is occupied. */
  detectors: Detector[];
  /** To allow electric trains to run on our infrastructure, we need to specify which parts of the infrastructure is electrified. */
  electrifications: Electrification[];
  /** These define the types of switches available for route management. */
  extended_switch_types: SwitchType[];
  /** `LevelCrossing` is an intersections where a railway line crosses a road */
  level_crossings: LevelCrossing[];
  /** `NeutralSections` are designated areas of rail infrastructure where train drivers are instructed to cut the power supply to the train, primarily for safety reasons. */
  neutral_sections: NeutralSection[];
  /** Operational point is also known in French as "Point Remarquable" (PR). One `OperationalPoint` is a **collection** of points (`OperationalPointParts`) of interest. */
  operational_points: OperationalPoint[];
  /** A `Route` is an itinerary in the infrastructure. A train path is a sequence of routes. Routes are used to reserve section of path with the interlocking. */
  routes: Route[];
  /** `Signals` are devices that visually convey information to train drivers about whether it is safe to proceed, stop, or slow down, based on the interlocking system and the specific signaling rules in place. */
  signals: Signal[];
  /** The `SpeedSections` represent speed limits (in meters per second) that are applied on some parts of the tracks. One `SpeedSection` can span on several track sections, and do not necessarily cover the whole track sections. Speed sections can overlap. */
  speed_sections: SpeedSection[];
  /** `Switches` allow for route control and redirection of trains. */
  switches: Switch[];
  /** `TrackSection`` is a segment of rail between switches that serves as a bidirectional path for trains, and can be defined as the longest possible stretch of track within a rail infrastructure. */
  track_sections: TrackSection[];
  /** The version of the RailJSON format. Defaults to the current version. */
  version: string;
};
export type InfraObject =
  | {
      obj_type: "TrackSection";
      railjson: TrackSection;
    }
  | {
      obj_type: "Signal";
      railjson: Signal;
    }
  | {
      obj_type: "NeutralSection";
      railjson: NeutralSection;
    }
  | {
      obj_type: "SpeedSection";
      railjson: SpeedSection;
    }
  | {
      obj_type: "Switch";
      railjson: Switch;
    }
  | {
      obj_type: "SwitchType";
      railjson: SwitchType;
    }
  | {
      obj_type: "Detector";
      railjson: Detector;
    }
  | {
      obj_type: "BufferStop";
      railjson: BufferStop;
    }
  | {
      obj_type: "Route";
      railjson: Route;
    }
  | {
      obj_type: "OperationalPoint";
      railjson: OperationalPoint;
    }
  | {
      obj_type: "Electrification";
      railjson: Electrification;
    }
  | {
      obj_type: "LevelCrossing";
      railjson: LevelCrossing;
    };
export type ObjectType =
  | "TrackSection"
  | "Signal"
  | "SpeedSection"
  | "Detector"
  | "NeutralSection"
  | "Switch"
  | "SwitchType"
  | "BufferStop"
  | "Route"
  | "OperationalPoint"
  | "Electrification"
  | "LevelCrossing";
export type AddOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
  /** Value to add to the target location. */
  value: unknown;
};
export type RemoveOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
};
export type ReplaceOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
  /** Value to replace with. */
  value: unknown;
};
export type MoveOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    to move value from. */
  from: string;
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
};
export type CopyOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    to copy value from. */
  from: string;
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
};
export type TestOperation = {
  /** JSON-Pointer value [RFC6901](https://tools.ietf.org/html/rfc6901) that references a location
    within the target document where the operation is performed. */
  path: string;
  /** Value to test against. */
  value: unknown;
};
export type PatchOperation =
  | (AddOperation & {
      op: "add";
    })
  | (RemoveOperation & {
      op: "remove";
    })
  | (ReplaceOperation & {
      op: "replace";
    })
  | (MoveOperation & {
      op: "move";
    })
  | (CopyOperation & {
      op: "copy";
    })
  | (TestOperation & {
      op: "test";
    });
export type Operation =
  | (InfraObject & {
      operation_type: "CREATE";
    })
  | ({
      obj_id: string;
      obj_type: ObjectType;
      /** Representation of JSON Patch (list of patch operations) */
      railjson_patch: PatchOperation[];
    } & {
      operation_type: "UPDATE";
    })
  | ({
      obj_id: string;
      obj_type: ObjectType;
    } & {
      operation_type: "DELETE";
    });
export type BoundingBox = {
  max_lat: number;
  max_lon: number;
  min_lat: number;
  min_lon: number;
};
export type ObjectRef = {
  obj_id: string;
  type: ObjectType;
};
export type InfraErrorType =
  | {
      error_type: "duplicated_group";
      original_group_path: string;
    }
  | {
      error_type: "empty_object";
    }
  | {
      error_type: "invalid_group";
      group: string;
      switch_type: string;
    }
  | {
      error_type: "invalid_reference";
      reference: ObjectRef;
    }
  | {
      error_type: "invalid_route";
    }
  | {
      error_type: "invalid_switch_ports";
    }
  | {
      error_type: "missing_route";
    }
  | {
      endpoint: Endpoint;
      error_type: "missing_buffer_stop";
    }
  | {
      error_type: "node_endpoints_not_unique";
    }
  | {
      error_type: "object_out_of_path";
      reference: ObjectRef;
    }
  | {
      error_type: "odd_buffer_stop_location";
    }
  | {
      error_type: "out_of_range";
      expected_range: number[];
      position: number;
      reference: ObjectRef;
    }
  | {
      error_type: "overlapping_electrifications";
      reference: ObjectRef;
    }
  | {
      error_type: "overlapping_speed_sections";
      reference: ObjectRef;
    }
  | {
      error_type: "overlapping_switches";
      reference: ObjectRef;
    }
  | {
      error_type: "unknown_port_name";
      port_name: string;
    }
  | {
      error_type: "unused_port";
      port_name: string;
    };
export type InfraError = {
  field: string | null;
  is_warning: boolean;
  obj_id: string;
  obj_type: ObjectType;
  sub_type: InfraErrorType;
};
export type GeoJsonPoint = {
  coordinates: GeoJsonPointValue;
  type: "Point";
};
export type RelatedOperationalPointPart = OperationalPointPart & {
  geo?: null | GeoJsonPoint;
};
export type RelatedOperationalPoint = {
  country_code: string;
  geo?: null | GeoJsonPoint;
  id: string;
  is_passenger_station: boolean;
  main_code: string;
  name: string;
  parts: RelatedOperationalPointPart[];
  plc?: null | string;
  secondary_code?: null | NonBlankString;
  secondary_name?: null | string;
  uic?: number | null;
  weight?: number | null;
};
export type OperationalPointReference =
  | {
      /** The object id of an operational point */
      operational_point: string;
      type: "id";
    }
  | {
      country_code: string;
      /** The operational point main code */
      main_code: string;
      /** An optional secondary code to identify a more specific location */
      secondary_code?: null | string;
      type: "domestic";
    }
  | {
      /** An optional secondary code to identify a more specific location */
      secondary_code?: null | string;
      type: "uic";
      /** The [UIC](https://en.wikipedia.org/wiki/List_of_UIC_country_codes) code of an operational point */
      uic: number;
    };
export type GeoJsonMultiPointValue = GeoJsonPointValue[];
export type GeoJsonMultiPoint = {
  coordinates: GeoJsonMultiPointValue;
  type: "MultiPoint";
};
export type GeoJsonMultiLineStringValue = GeoJsonLineStringValue[];
export type GeoJsonMultiLineString = {
  coordinates: GeoJsonMultiLineStringValue;
  type: "MultiLineString";
};
export type GeoJsonPolygonValue = GeoJsonLineStringValue[];
export type GeoJsonPolygon = {
  coordinates: GeoJsonPolygonValue;
  type: "Polygon";
};
export type GeoJsonMultiPolygonValue = GeoJsonPolygonValue[];
export type GeoJsonMultiPolygon = {
  coordinates: GeoJsonMultiPolygonValue;
  type: "MultiPolygon";
};
export type GeoJson =
  | GeoJsonPoint
  | GeoJsonMultiPoint
  | GeoJsonLineString
  | GeoJsonMultiLineString
  | GeoJsonPolygon
  | GeoJsonMultiPolygon;
export type InfraObjectWithGeometry = {
  geographic: GeoJson;
  obj_id: string;
  railjson: object;
};
export type NullableInfraObject = null | InfraObjectWithGeometry;
export type CorePropertyGeometryProjection = {
  /** Geometric offsets in millimeters, processed using haversine formula.
    Starts with 0 and is increasing. */
  geom_offsets: number[];
  /** Topological offsets in millimeters.
    Starts with 0 and is increasing. */
  topo_offsets: number[];
};
export type CoreOperationalPointOnPath = {
  country_code: string;
  /** Id of the operational point */
  id: string;
  is_passenger_station: boolean;
  main_code: string;
  name: string;
  /** The part along the path */
  part: OperationalPointPart;
  /** Primary Location Code : https://rne.eu/it/products/ccs/crd/ */
  plc?: null | string;
  /** Distance from the beginning of the path in mm */
  position: number;
  secondary_code?: null | NonBlankString;
  secondary_name?: null | string;
  uic?: number | null;
  /** Importance of the operational point */
  weight: number | null;
};
export type PathProperties = {
  /** Curves along the path */
  curves: {
    /** List of `n` boundaries of the ranges.
        A boundary is a distance from the beginning of the path in mm. */
    boundaries: number[];
    /** List of `n+1` values associated to the ranges */
    values: number[];
  };
  /** Electrification modes and neutral section along the path */
  electrifications: {
    /** List of `n` boundaries of the ranges.
        A boundary is a distance from the beginning of the path in mm. */
    boundaries: number[];
    /** List of `n+1` values associated to the ranges */
    values: (
      | {
          type: "electrification";
          voltage: string;
        }
      | {
          lower_pantograph: boolean;
          type: "neutral_section";
        }
      | {
          type: "non_electrified";
        }
    )[];
  };
  /** Curve to map topological offset to geometric offset on the path */
  geom_projection: CorePropertyGeometryProjection;
  /** Geometry of the path */
  geometry: GeoJsonLineString;
  /** Operational points along the path */
  operational_points: CoreOperationalPointOnPath[];
  /** Slopes along the path */
  slopes: {
    /** List of `n` boundaries of the ranges.
        A boundary is a distance from the beginning of the path in mm. */
    boundaries: number[];
    /** List of `n+1` values associated to the ranges */
    values: number[];
  };
  /** Zones along the path */
  zones: {
    /** List of `n` boundaries of the ranges.
        A boundary is a distance from the beginning of the path in mm. */
    boundaries: number[];
    /** List of `n+1` values associated to the ranges */
    values: string[];
  };
};
export type EditoastAuthorizerForbidden = {
  context: object;
  message: string;
  status: 403;
  type: "editoast:authorizer:forbidden";
};
export type EditoastInfraNotFound = {
  context: {
    infra_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:infra:not_found";
};
export type EditoastCore = {
  context: object;
  message: string;
  status: 500;
  type: "editoast:core";
};
export type CoreTrackRange = {
  /** The beginning of the range in mm. */
  begin: number;
  /** The direction of the range. */
  direction: Direction;
  /** The end of the range in mm. */
  end: number;
  /** The track section identifier. */
  track_section: string;
};
export type PathPropertiesInput = {
  /** List of track sections */
  track_section_ranges: CoreTrackRange[];
};
export type Identifier = string;
export type PathfindingOutput = {
  detectors: Identifier[];
  switches_directions: {
    [key: string]: string;
  };
  track_ranges: DirectionalTrackRange[];
};
export type PathfindingTrackLocationInput = {
  position: number;
  track: string;
};
export type InfraPathfindingInput = {
  ending: PathfindingTrackLocationInput;
  starting: PathfindingTrackLocationInput;
};
export type CoreObjectRange = {
  /** The beginning of the range in mm. */
  begin: number;
  /** The end of the range in mm. */
  end: number;
  /** The object identifier. */
  id: string;
};
export type CoreTrainPath = {
  /** Block ranges, in order. */
  blocks: CoreObjectRange[];
  /** Route ranges, in order. */
  routes: CoreObjectRange[];
  /** Track section ranges, in order. */
  track_section_ranges: CoreTrackRange[];
};
export type CorePathfindingResult = {
  /** The indexes of the path items where the train backtracks */
  backtrack_path_items?: number[] | null;
  /** Length of the path in mm */
  length: number;
  /** Full description of the path data */
  path: CoreTrainPath;
  /** The path offset in mm of each path item given as input of the pathfinding
    The first value is always `0` (beginning of the path) and the last one is always equal to the `length` of the path in mm */
  path_item_positions: number[];
};
export type TrackOffset = {
  /** Offset in mm */
  offset: number;
  /** Track section identifier */
  track: string;
};
export type OperationalPointPartReference = {
  local_track_name?: null | string;
  operational_point: OperationalPointReference;
};
export type PathItemLocation =
  | (TrackOffset & {
      type: "track_offset";
    })
  | (OperationalPointPartReference & {
      type: "operational_point_part_reference";
    });
export type CorePathfindingInputError =
  | {
      error_type: "invalid_path_items";
      items: {
        index: number;
        path_item: PathItemLocation;
      }[];
    }
  | {
      error_type: "not_enough_path_items";
    }
  | {
      error_type: "unauthorized_rolling_stock";
      rolling_stock_id: number;
    }
  | {
      error_type: "rolling_stock_not_found";
      rolling_stock_name: string;
    }
  | {
      error_type: "zero_length_path";
    };
export type CoreOffsetRange = {
  end: number;
  start: number;
};
export type CoreIncompatibleOffsetRangeWithValue = {
  range: CoreOffsetRange;
  value: string;
};
export type CoreIncompatibleOffsetRange = {
  range: CoreOffsetRange;
};
export type CoreIncompatibleConstraints = {
  incompatible_electrification_ranges: CoreIncompatibleOffsetRangeWithValue[];
  incompatible_gauge_ranges: CoreIncompatibleOffsetRange[];
  incompatible_signaling_system_ranges: CoreIncompatibleOffsetRangeWithValue[];
};
export type CorePathfindingNotFound =
  | {
      error_type: "not_found_in_blocks";
      length: number;
      track_section_ranges: CoreTrackRange[];
    }
  | {
      error_type: "not_found_in_routes";
      length: number;
      track_section_ranges: CoreTrackRange[];
    }
  | {
      error_type: "not_found_in_tracks";
    }
  | {
      error_type: "incompatible_constraints";
      incompatible_constraints: CoreIncompatibleConstraints;
      relaxed_constraints_path: CorePathfindingResult;
    };
export type PathfindingFailure =
  | (CorePathfindingInputError & {
      failed_status: "pathfinding_input_error";
    })
  | (CorePathfindingNotFound & {
      failed_status: "pathfinding_not_found";
    });
export type PathfindingResult =
  | (CorePathfindingResult & {
      status: "success";
    })
  | (PathfindingFailure & {
      status: "failure";
    });
export type ForcedStopType = "GENERAL_STOP" | "OVERTAKE";
export type OperationalPointStop = {
  id: string;
  stop_type: ForcedStopType;
};
export type PathfindingItem = {
  can_backtrack: boolean;
  location: PathItemLocation;
};
export type SupportedSignalingSystemVariant =
  | "BAL"
  | "BAPR"
  | "TVM300"
  | "TVM430"
  | "ETCS_LEVEL2";
export type PathfindingInput = {
  /** Set of authorized track section ids, empty means no restriction */
  allowed_track_sections?: string[];
  /** List of operational points where stop is mandatory */
  forced_op_stops?: OperationalPointStop[];
  /** List of waypoints given to the pathfinding */
  path_items: PathfindingItem[];
  /** Can the rolling stock run on non-electrified tracks */
  rolling_stock_is_thermal: boolean;
  /** Rolling stock length in millimeters */
  rolling_stock_length: number;
  /** The loading gauge of the rolling stock */
  rolling_stock_loading_gauge: LoadingGaugeType;
  /** Rolling stock maximum speed */
  rolling_stock_maximum_speed: number;
  /** List of supported electrification modes.
    Empty if does not support any electrification */
  rolling_stock_supported_electrifications: string[];
  /** List of supported signaling systems */
  rolling_stock_supported_signaling_systems: SupportedSignalingSystemVariant[];
  /** Speed limit tag, used to estimate the travel time */
  speed_limit_tag?: string | null;
  /** Stop the train at the next block-delimiting signal,
    staying in the same block and keeping the tail on the initial position */
  stops_at_end_of_block?: boolean | null;
};
export type RoutePath = {
  switches_directions: {
    group_id: string;
    switch_id: string;
  }[];
  track_ranges: DirectionalTrackRange[];
};
export type EditoastLayersLayerNotFound = {
  context: {
    expected_names: string[];
    layer_name: string;
  };
  message: string;
  status: 404;
  type: "editoast:layers:layer_not_found";
};
export type EditoastLayersViewNotFound = {
  context: {
    expected_names: string[];
    view_name: string;
  };
  message: string;
  status: 404;
  type: "editoast:layers:view_not_found";
};
export type EditoastValkeyInternal = {
  context: object;
  message: string;
  status: 500;
  type: "editoast:valkey:internal";
};
export type EditoastValkeyPool = {
  context: object;
  message: string;
  status: 500;
  type: "editoast:valkey:pool";
};
export type PositiveDuration = string;
export type LightModeEffortCurves = {
  is_electric: boolean;
  power_restriction_codes: string[];
};
export type LightEffortCurves = {
  default_mode: string;
  modes: {
    [key: string]: LightModeEffortCurves;
  };
};
export type RollingStockMetadata = {
  detail: string;
  family: string;
  grouping: string;
  number: string;
  reference: string;
  series: string;
  subseries: string;
  type: string;
  unit: string;
};
export type TrainMainCategory =
  | "HIGH_SPEED_TRAIN"
  | "INTERCITY_TRAIN"
  | "REGIONAL_TRAIN"
  | "NIGHT_TRAIN"
  | "COMMUTER_TRAIN"
  | "FREIGHT_TRAIN"
  | "FAST_FREIGHT_TRAIN"
  | "TRAM_TRAIN"
  | "TOURISTIC_TRAIN"
  | "WORK_TRAIN";
export type SpeedIntervalValueCurve = {
  /** Speed in m/s (sorted ascending)
    External bounds are implicit to [0, rolling_stock.max_speed] */
  boundaries: number[];
  /** Interval values, must be >= 0 (unit to be made explicit at use)
    There must be one more value than boundaries */
  values: number[];
};
export type EtcsBrakeParams = {
  /** A_brake_emergency: the emergency deceleration curve (values > 0 m/s²) */
  gamma_emergency: SpeedIntervalValueCurve;
  /** A_brake_normal_service: the normal service deceleration curve used to compute guidance curve (values > 0 m/s²) */
  gamma_normal_service: SpeedIntervalValueCurve;
  /** A_brake_service: the full service deceleration curve (values > 0 m/s²) */
  gamma_service: SpeedIntervalValueCurve;
  /** Kdry_rst: the rolling stock deceleration correction factors for dry rails
    Boundaries should be the same as gammaEmergency
    Values (no unit) should be contained in [0, 1] */
  k_dry: SpeedIntervalValueCurve;
  /** Kn-: the correction acceleration factor on normal service deceleration in negative gradients
    Values (in m/s²) should be contained in [0, 10] */
  k_n_neg: SpeedIntervalValueCurve;
  /** Kn+: the correction acceleration factor on normal service deceleration in positive gradients
    Values (in m/s²) should be contained in [0, 10] */
  k_n_pos: SpeedIntervalValueCurve;
  /** Kwet_rst: the rolling stock deceleration correction factors for wet rails
    Boundaries should be the same as gammaEmergency
    Values (no unit) should be contained in [0, 1] */
  k_wet: SpeedIntervalValueCurve;
  /** T_be: safe brake build up time in s */
  t_be: number;
  /** T_bs1: time service break in s used for SBI1 computation */
  t_bs1: number;
  /** T_bs2: time service break in s used for SBI2 computation */
  t_bs2: number;
  /** T_traction_cut_off: time delay in s from the traction cut-off command to the moment the acceleration due to traction is zero */
  t_traction_cut_off: number;
};
export type SupportedSignalingSystem =
  | {
      type: "BAL";
    }
  | {
      type: "BAPR";
    }
  | {
      type: "TVM300";
    }
  | {
      type: "TVM430";
    }
  | {
      brake_params: EtcsBrakeParams;
      type: "ETCS_LEVEL2";
    };
export type LightRollingStock = {
  base_power_class: string | null;
  effort_curves: LightEffortCurves;
  id: number;
  /** Length in m */
  length: number;
  loading_gauge: LoadingGaugeType;
  locked: boolean;
  /** Mass in kg */
  mass: number;
  /** Velocity in m·s⁻¹ */
  max_speed: number;
  metadata: null | RollingStockMetadata;
  name: string;
  other_categories: TrainMainCategory[];
  power_restrictions: {
    [key: string]: string;
  };
  primary_category: TrainMainCategory;
  railjson_version: string;
  supported_signaling_systems: SupportedSignalingSystem[];
};
export type RollingStockLivery = {
  compound_image_id?: number | null;
  id: number;
  name: string;
  rolling_stock_id: number;
};
export type LightRollingStockWithLiveries = LightRollingStock & {
  liveries: RollingStockLivery[];
};
export type Tags = string[];
export type OperationalPointReferenceNode =
  | (TrackOffset & {
      type: "track_offset";
    })
  | {
      operational_point: OperationalPointReference;
      type: "operational_point_reference";
    };
export type MacroNodeResponse = {
  full_name?: string | null;
  id: number;
  is_collapsed: boolean;
  labels: Tags;
  node_location: OperationalPointReferenceNode;
  position_x: number;
  position_y: number;
  short_name?: string | null;
};
export type MacroNodeListResponse = PaginationStats & {
  results: MacroNodeResponse[];
};
export type MacroNodeBatchResponse = {
  macro_nodes: MacroNodeResponse[];
};
export type MacroNodeForm = {
  full_name?: string | null;
  is_collapsed?: boolean;
  labels: Tags;
  node_location: OperationalPointReferenceNode;
  position_x: number;
  position_y: number;
  short_name?: string | null;
};
export type MacroNodeBatchForm = {
  macro_nodes: MacroNodeForm[];
  scenario_id: number;
};
export type MacroNoteResponse = {
  id: number;
  labels: Tags;
  text: string;
  title: string;
  x: number;
  y: number;
};
export type MacroNoteListResponse = PaginationStats & {
  results: MacroNoteResponse[];
};
export type MacroNoteBatchResponse = {
  macro_notes: MacroNoteResponse[];
};
export type MacroNoteForm = {
  labels: Tags;
  text: string;
  title: string;
  x: number;
  y: number;
};
export type MacroNoteBatchForm = {
  macro_notes: MacroNoteForm[];
  scenario_id: number;
};
export type Project = {
  budget?: number | null;
  creation_date: string;
  description?: string | null;
  funders?: string | null;
  id: number;
  image?: number | null;
  last_modification: string;
  name: string;
  objectives?: string | null;
  tags: Tags;
};
export type ProjectWithStudies = Project & {
  studies_count: number;
};
export type ProjectCreateForm = {
  budget?: number | null;
  description?: string | null;
  funders?: string | null;
  /** The id of the image document */
  image?: number | null;
  name: string;
  objectives?: string | null;
  tags?: Tags;
};
export type ProjectPatchForm = {
  budget?: number | null;
  description?: string | null;
  funders?: string | null;
  /** The id of the image document */
  image?: number | null;
  name?: string | null;
  objectives?: string | null;
  tags?: null | Tags;
};
export type Comfort = "STANDARD" | "AIR_CONDITIONING" | "HEATING";
export type EffortCurveConditions = {
  comfort: null | Comfort;
  electrical_profile_level: string | null;
  power_restriction_code: string | null;
};
export type EffortCurve = {
  /** Max efforts in N. Must contains the same number of elements as `speeds`. */
  max_efforts: number[];
  /** Speeds in m/s. Must contains the same number of elements as `max_efforts` */
  speeds: number[];
};
export type ConditionalEffortCurve = {
  cond: EffortCurveConditions;
  curve: EffortCurve;
};
export type ModeEffortCurves = {
  curves: ConditionalEffortCurve[];
  default_curve: EffortCurve;
  is_electric: boolean;
};
export type EffortCurves = {
  default_mode: string;
  modes: {
    [key: string]: ModeEffortCurves;
  };
};
export type SpeedDependantPower = {
  powers: number[];
  speeds: number[];
};
export type RefillLaw = {
  soc_ref: number;
  tau: number;
};
export type EnergyStorage = {
  capacity: number;
  refill_law: null | RefillLaw;
  soc: number;
  soc_max: number;
  soc_min: number;
};
export type EnergySource =
  | {
      efficiency: number;
      energy_source_type: "Electrification";
      max_input_power: SpeedDependantPower;
      max_output_power: SpeedDependantPower;
    }
  | {
      efficiency: number;
      energy_source_type: "PowerPack";
      energy_storage: EnergyStorage;
      max_input_power: SpeedDependantPower;
      max_output_power: SpeedDependantPower;
    }
  | {
      efficiency: number;
      energy_source_type: "Battery";
      energy_storage: EnergyStorage;
      max_input_power: SpeedDependantPower;
      max_output_power: SpeedDependantPower;
    };
export type RollingResistancePerWeight = {
  /**  Solid friction in N·kg⁻¹; N = kg⋅m⋅s⁻²
    Acceleration in m·s⁻² */
  A: number;
  /**  Viscosity friction in (N·kg⁻¹)·(m/s)⁻¹; N = kg⋅m⋅s⁻²
    Viscosity friction per weight in s⁻¹ */
  B: number;
  /**  Aerodynamic drag per kg in (N·kg⁻¹)·(m/s)⁻²; N = kg⋅m⋅s⁻²
    Aerodynamic drag per kg in m⁻¹ */
  C: number;
  type: string;
};
export type RollingStock = {
  base_power_class: string | null;
  /** Acceleration in m·s⁻² */
  comfort_acceleration: number;
  /** Acceleration in m·s⁻² */
  const_gamma: number;
  effort_curves: EffortCurves;
  /** Duration in s */
  electrical_power_startup_time: number | null;
  energy_sources: EnergySource[];
  id: number;
  inertia_coefficient: number;
  /** Length in m */
  length: number;
  loading_gauge: LoadingGaugeType;
  locked: boolean;
  /** Mass in kg */
  mass: number;
  /** Velocity in m·s⁻¹ */
  max_speed: number;
  metadata: null | RollingStockMetadata;
  name: string;
  other_categories: TrainMainCategory[];
  power_restrictions: {
    [key: string]: string;
  };
  primary_category: TrainMainCategory;
  railjson_version: string;
  /** Duration in s */
  raise_pantograph_time: number | null;
  rolling_resistance: RollingResistancePerWeight;
  /** Acceleration in m·s⁻² */
  startup_acceleration: number;
  /** Duration in s */
  startup_time: number;
  supported_signaling_systems: SupportedSignalingSystem[];
  version: number;
};
export type RollingStockForm = {
  base_power_class: string | null;
  /** Acceleration in m·s⁻² */
  comfort_acceleration: number;
  /**  The constant gamma braking coefficient used when NOT circulating
     under ETCS/ERTMS signaling system
    Acceleration in m·s⁻² */
  const_gamma: number;
  effort_curves: EffortCurves;
  /**  The time the train takes before actually using electrical power (in seconds).
     Is null if the train is not electric.
    Duration in s */
  electrical_power_startup_time?: number | null;
  energy_sources?: EnergySource[];
  inertia_coefficient: number;
  /** Length in m */
  length: number;
  loading_gauge: LoadingGaugeType;
  /** Mass in kg */
  mass: number;
  /** Velocity in m·s⁻¹ */
  max_speed: number;
  metadata?: null | RollingStockMetadata;
  name: string;
  other_categories: TrainMainCategory[];
  /** Mapping of power restriction code to power class */
  power_restrictions: {
    [key: string]: string;
  };
  primary_category: TrainMainCategory;
  railjson_version?: string;
  /**  The time it takes to raise this train's pantograph in seconds.
     Is null if the train is not electric.
    Duration in s */
  raise_pantograph_time?: number | null;
  rolling_resistance: RollingResistancePerWeight;
  /** Acceleration in m·s⁻² */
  startup_acceleration: number;
  /** Duration in s */
  startup_time: number;
  supported_signaling_systems: SupportedSignalingSystem[];
};
export type RollingStockWithLiveries = RollingStock & {
  liveries: RollingStockLivery[];
};
export type RollingStockLiveryCreateForm = {
  images: number[][];
  name: string;
};
export type RollingStockLockedUpdateForm = {
  /** New locked value */
  locked: boolean;
};
export type ScenarioReference = {
  project_id: number;
  project_name: string;
  scenario_id: number;
  scenario_name: string;
  study_id: number;
  study_name: string;
};
export type EditoastRoundTripsDuplicateTrainIds = {
  context: object;
  message: string;
  status: 400;
  type: "editoast:round_trips:duplicate_train_ids";
};
export type RoundTrips = {
  /** List of one-way trains */
  one_ways?: number[];
  /** List of round trips, each represented by a tuple */
  round_trips?: number[][];
};
export type Scenario = {
  creation_date: string;
  description: string;
  electrical_profile_set_id?: number;
  id: number;
  infra_id: number;
  last_modification: string;
  name: string;
  study_id: number;
  tags: Tags;
};
export type TimetableType = "CALENDAR" | "HOURLY";
export type TimetableSummary = {
  id: number;
  name?: string | null;
  type: TimetableType;
};
export type ScenarioWithDetails = Scenario & {
  infra_name: string;
  timetable_summaries: TimetableSummary[];
  train_schedules_count: number;
};
export type ScenarioCreateForm = {
  description?: string;
  electrical_profile_set_id?: number | null;
  infra_id: number;
  name: string;
  study_id: number;
  tags?: Tags;
  timetable_ids?: number[];
};
export type Study = {
  actual_end_date?: string | null;
  budget?: number | null;
  business_code?: string | null;
  creation_date: string;
  description?: string | null;
  expected_end_date?: string | null;
  id: number;
  last_modification: string;
  name: string;
  project_id: number;
  service_code?: string | null;
  start_date?: string | null;
  state: string;
  study_type?: string | null;
  tags: Tags;
};
export type ScenarioResponse = Scenario & {
  infra_name: string;
  project: Project;
  study: Study;
  timetable_summaries: TimetableSummary[];
  train_schedules_count: number;
};
export type ScenarioPatchForm = {
  description?: string | null;
  electrical_profile_set_id?: number | null;
  infra_id?: number | null;
  name?: string | null;
  tags?: null | Tags;
  timetable_ids?: number[] | null;
};
export type ScenarioEvent =
  | (MacroNoteResponse & {
      type: "MacroNoteUpserted";
    })
  | {
      id: number;
      type: "MacroNoteDeleted";
    };
export type ScenarioEventMessage =
  | {
      Event: {
        at: string;
        event: ScenarioEvent;
      };
    }
  | "FatalError";
export type EditoastMatchMacroNodesScenarioNotFound = {
  context: {
    scenario_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:match_macro_nodes:scenario_not_found";
};
export type SearchResultItemTrack = {
  infra_id: number;
  line_code: number;
  line_name: string;
};
export type SearchResultItemOperationalPointTrackSections = {
  position: number;
  track: string;
};
export type SearchResultItemOperationalPoint = {
  country_code: string;
  geographic?: null | GeoJsonPoint;
  infra_id: number;
  is_passenger_station: boolean;
  main_code: string;
  name: string;
  obj_id: string;
  secondary_code?: string | null;
  secondary_name?: string | null;
  track_sections: SearchResultItemOperationalPointTrackSections[];
  uic?: number | null;
};
export type SearchResultItemSignal = {
  geographic: GeoJsonPoint;
  infra_id: number;
  label: string;
  line_code: number;
  line_name: string;
  obj_id: string;
  settings: string[];
  signaling_systems: string[];
  sprite?: string | null;
  sprite_signaling_system?: string | null;
};
export type SearchResultItemProject = {
  description: string;
  id: number;
  image: number | null;
  last_modification: string;
  name: string;
  studies_count: number;
  tags: string[];
};
export type SearchResultItemStudy = {
  budget: number | null;
  business_code: string | null;
  description: string | null;
  id: number;
  last_modification: string;
  name: string;
  project_id: number;
  scenarios_count: number;
  service_code: string | null;
  study_type: string | null;
  tags: string[];
};
export type SearchResultItemScenario = {
  description: string;
  electrical_profile_set_id: number | null;
  id: number;
  infra_id: number;
  infra_name: string;
  last_modification: string;
  name: string;
  study_id: number;
  tags: string[];
  train_schedules_count: number;
};
export type Margins = {
  boundaries: NonBlankString[];
  /** The values of the margins. Must contains one more element than the boundaries
    Can be a percentage `X%` or a time in minutes per 100 kilometer `Xmin/100km` */
  values: string[];
};
export type TrainScheduleOptions = {
  stops_at_end_of_block?: boolean;
  use_electrical_profiles?: boolean;
  use_speed_limits_for_simulation?: boolean;
};
export type PathItem = {
  /** The unique key of the path item.
    This is used to reference path items in the train schedule. */
  key: string;
  location: PathItemLocation;
};
export type PowerRestrictionItem = {
  from: string;
  to: string;
  value: string;
};
export type ReceptionSignal = "OPEN" | "STOP" | "SHORT_SLIP_STOP";
export type ScheduleItem = {
  arrival?: null | PositiveDuration;
  /** Position on the path of the schedule item. */
  at: string;
  can_backtrack?: boolean;
  reception_signal?: ReceptionSignal;
  reference_base_arrival?: null | PositiveDuration;
  reference_position?: number | null;
  stop_for?: null | PositiveDuration;
};
export type SearchResultItemTrainSchedule = {
  comfort: number;
  constraint_distribution: number;
  id: number;
  initial_speed: number;
  labels: (string | null)[];
  margins: Margins;
  options: TrainScheduleOptions;
  path: PathItem[];
  power_restrictions: PowerRestrictionItem[];
  rolling_stock_name: string;
  schedule: ScheduleItem[];
  speed_limit_tag?: string | null;
  /** For calendar timetables: elapsed ms since 1970-01-01T00:00:00Z.
    For hourly timetables: elapsed ms since the timetable start. */
  start_time: number;
  timetable_id: number;
  train_name: string;
};
export type SearchResultItemUser = {
  id: number;
  name: string;
};
export type SearchResultItemGroup = {
  id: number;
  name: string;
};
export type SearchResultItemMacroNode = {
  full_name: string | null;
  id: number;
  is_collapsed: boolean;
  labels: (string | null)[];
  node_location: OperationalPointReferenceNode;
  position_x: number;
  position_y: number;
  scenario_id: number;
  short_name: string | null;
};
export type SearchResultItem =
  | SearchResultItemTrack
  | SearchResultItemOperationalPoint
  | SearchResultItemSignal
  | SearchResultItemProject
  | SearchResultItemStudy
  | SearchResultItemScenario
  | SearchResultItemTrainSchedule
  | SearchResultItemUser
  | SearchResultItemGroup
  | SearchResultItemMacroNode;
export type SearchObjectType =
  | "track"
  | "signal"
  | "project"
  | "study"
  | "scenario"
  | "trainschedule"
  | "operationalpoint"
  | "user"
  | "group"
  | "macronode";
export type SearchQuery = boolean | number | number | string | object;
export type SearchPayload = {
  /** Whether to return the SQL query instead of executing it
    
    Only available in debug builds. */
  dry?: boolean;
  /** The object kind to query - run `editoast search list` to get all possible values */
  object: SearchObjectType;
  /** The query to run */
  query: SearchQuery;
};
export type TrainSchedulePartBound = {
  /** Id of the operational point of the corresponding step in the train schedule's path. */
  op_id: string;
  /** Index of the path step in the train schedule's path */
  path_step_index: number;
  /** Scheduled time of the step in milliseconds from 1970-01-01 00:00:00 UTC. */
  time_ms: number;
};
export type TrainSchedulePart = {
  /** Path step of the train_schedule where the part begins */
  from: TrainSchedulePartBound;
  /** Path step of the train_schedule where the part ends */
  to: TrainSchedulePartBound;
  train_schedule_id: number;
};
export type JourneyProposals = {
  /** Each journey is a list of train schedule parts. */
  journeys: TrainSchedulePart[][];
};
export type JourneySearchQuery = {
  destination: OperationalPointPartReference;
  infra_id: number;
  origin: OperationalPointPartReference;
  /** If true, the search is made on the entire origin and destination stations:
    all the op sharing the country code + main code with the given ones are considered. */
  search_whole_stations?: boolean;
  /** Amount of milliseconds from 1970-01-01 00:00:00 UTC to the center of the start window.
    
    The start window is defined as the time between
    `start_sec - start_tolerance` and `start_sec + start_tolerance`. */
  start_ms: number;
  /** Half the time of the start window in milliseconds.
    
    The start window is defined as the time between
    `start_sec - start_tolerance` and `start_sec + start_tolerance`. */
  start_tolerance: number;
  /** Until daily patterns are supported, timetables must be calendar anchored on 1970-01-01 UTC. */
  timetable_ids: number[];
  /** Constant time for a transfer/footpath in the same stop in milliseconds.
    
    The algorithm assumes that changing from one train to another in a stop
    always take this constant time. */
  transfer_ms: number;
};
export type SearchJourneyEnvironmentResponse = {
  id: number;
  infra_id: number;
  timetable_ids: number[];
};
export type EditoastTimetableSimilarTrainsRollingStockNotFound = {
  context: {
    rolling_stock_name: string;
  };
  message: string;
  status: 400;
  type: "editoast:timetable:similar_trains:rolling_stock_not_found";
};
export type EditoastTimetableSimilarTrainsSpeedLimitNotFound = {
  context: {
    speed_limit_tag: string;
  };
  message: string;
  status: 400;
  type: "editoast:timetable:similar_trains:speed_limit_not_found";
};
export type EditoastTimetableSimilarTrainsInvalidTrain = {
  context: object;
  message: string;
  status: 400;
  type: "editoast:timetable:similar_trains:invalid_train";
};
export type EditoastTimetableSimilarTrainsEmptyTrainsTraffic = {
  context: object;
  message: string;
  status: 404;
  type: "editoast:timetable:similar_trains:empty_trains_traffic";
};
export type SimilarTrainWaypoint = {
  id: string;
  stop: boolean;
};
export type RequirementType = "TRAIN" | "WORK_SCHEDULE";
export type RequirementId = {
  id: string;
  type: RequirementType;
};
export type SimDebugConflictReport = {
  at: string;
  best_remaining_time: number;
  current_travel_time: number;
  lastOPName?: string | null;
  lat: number;
  lon: number;
  path_geometry?: GeoJsonLineString;
  source?: null | RequirementId;
  time_lost: number;
};
export type SimDebugFailureReport = {
  closest_conflicts: SimDebugConflictReport[];
  largest_conflicts: SimDebugConflictReport[];
};
export type SimDebugEngineeringAllowanceRange = {
  added_duration: number;
  from: number;
  to: number;
};
export type SimDebugTrainZoneRequirement = {
  begin_time: number;
  end_time: number;
  source?: null | RequirementId;
  zone_name: string;
};
export type DriverAction = "TRACTING" | "BRAKING" | "COASTING";
export type CoreDriverActions = {
  /** List of `n` boundaries of the ranges.
    A boundary is a distance from the beginning of the path in mm.
    Origin and Destination are not present (they are implicitly included). */
  boundaries: number[];
  /** List of `n+1` values associated to the ranges */
  values: DriverAction[];
};
export type CoreReportTrain = {
  /** Describes the driver actions at each point on the path */
  driver_actions: CoreDriverActions;
  /** Total energy consumption */
  energy_consumption: number;
  /** Time in ms at which the train *arrives* at each path item given as input of the pathfinding
    The first value is always `0` (beginning of the path) and the last one, the arrival time of the path's last step.
    
    In case multiple path items are at the same position, the stop duration
    of the earlier ones are added to the path item time of the next. For
    example, if A and B are at the same position, and A has a stop duration
    of 2s, then the path item time of B will be equal to the path item time
    of A plus 2s. */
  path_item_times: number[];
  /** List of positions of a train
    Both positions (in mm) and times (in ms) must have the same length
    The length of positions and times is arbitrary and comes from a curve simplification
    made in core */
  positions: number[];
  /** List of speeds associated to a position */
  speeds: number[];
  /** List of times of a train
    The first value is always `0` and the last one is always the total duration of the simulation. */
  times: number[];
};
export type CoreRoutingZoneRequirement = {
  /** Time in ms since a reference point that depends on which struct embeds this one:
    - in `TrainRequirements` & `TrainRequirementsById` (conflict detection & timetable
      requirements): a request-wide origin shared by all trains, `work_schedules` and the
      response (`1970-01-01T00:00:00Z` for calendar timetables, the timetable start for
      hourly ones);
    - in `CompleteReportTrain` (simulation results): the train's own `start_time`. */
  end_time: number;
  entry_detector: string;
  exit_detector: string;
  switches: {
    [key: string]: string;
  };
  zone: string;
};
export type CoreRoutingRequirement = {
  /** Time in ms since a reference point that depends on which struct embeds this one:
    - in `TrainRequirements` & `TrainRequirementsById` (conflict detection & timetable
      requirements): a request-wide origin shared by all trains, `work_schedules` and the
      response (`1970-01-01T00:00:00Z` for calendar timetables, the timetable start for
      hourly ones);
    - in `CompleteReportTrain` (simulation results): the train's own `start_time`. */
  begin_time: number;
  route: string;
  zones: CoreRoutingZoneRequirement[];
};
export type CoreSignalCriticalPosition = {
  /** Position in mm */
  position: number;
  signal: string;
  state: string;
  /** Time in ms */
  time: number;
};
export type CoreSpacingRequirement = {
  /** Time in ms since a reference point that depends on which struct embeds this one:
    - in `TrainRequirements` & `TrainRequirementsById` (conflict detection & timetable
      requirements): a request-wide origin shared by all trains, `work_schedules` and the
      response (`1970-01-01T00:00:00Z` for calendar timetables, the timetable start for
      hourly ones);
    - in `CompleteReportTrain` (simulation results): the train's own `start_time`. */
  begin_time: number;
  /** Time in ms: see begin_time */
  end_time: number;
  zone: string;
};
export type CoreZoneUpdate = {
  is_entry: boolean;
  position: number;
  time: number;
  zone: string;
};
export type CoreSpeedLimitProperty = {
  /** source of the speed-limit if relevant (tag used) */
  source?:
    | null
    | (
        | {
            speed_limit_source_type: "given_train_tag";
            tag: string;
          }
        | {
            speed_limit_source_type: "fallback_tag";
            tag: string;
          }
        | {
            speed_limit_source_type: "unknown_tag";
          }
      );
  /** in meters per second */
  speed: number;
};
export type CoreSpeedLimitProperties = {
  /** List of `n` boundaries of the ranges (block path).
    A boundary is a distance from the beginning of the path in mm.
    Origin and Destination are not present (they are implicitly included). */
  boundaries: number[];
  /** List of `n+1` values associated to the ranges */
  values: CoreSpeedLimitProperty[];
};
export type SimulationResponseSuccess = {
  /** Simulation without any regularity margins */
  base: CoreReportTrain;
  electrical_profiles: {
    /** List of `n` boundaries of the ranges (block path).
        A boundary is a distance from the beginning of the path in mm.
        Origin and Destination are not present (they are implicitly included). */
    boundaries: number[];
    /** List of `n+1` values associated to the ranges */
    values: (
      | {
          electrical_profile_type: "no_profile";
        }
      | {
          electrical_profile_type: "profile";
          handled: boolean;
          profile?: string | null;
        }
    )[];
  };
  /** Simulation that takes into account the regularity margins and the schedule item times */
  final_output: CoreReportTrain & {
    routing_requirements: CoreRoutingRequirement[];
    signal_critical_positions: CoreSignalCriticalPosition[];
    spacing_requirements: CoreSpacingRequirement[];
    zone_updates: CoreZoneUpdate[];
  };
  mrsp: CoreSpeedLimitProperties;
  /** Simulation that takes into account the regularity margins */
  provisional: CoreReportTrain;
};
export type SimDebugZoneLocation = {
  from: number;
  name: string;
  to: number;
};
export type SimDebugData = {
  departure_time: string;
  engineering_allowances_ranges: SimDebugEngineeringAllowanceRange[];
  other_requirements: SimDebugTrainZoneRequirement[];
  path_properties: PathProperties;
  sim_output?: null | SimulationResponseSuccess;
  train_positions: number[];
  train_times: number[];
  zone_locations: SimDebugZoneLocation[];
};
export type EditoastStdcmDebugS3 = {
  context: {
    message: string;
    path: string;
  };
  message: string;
  status: 500;
  type: "editoast:stdcm_debug:s3";
};
export type EditoastStdcmDebugJsonParse = {
  context: {
    message: string;
    path: string;
  };
  message: string;
  status: 500;
  type: "editoast:stdcm_debug:json_parse";
};
export type EditoastStdcmDebugS3NotConfigured = {
  context: object;
  message: string;
  status: 503;
  type: "editoast:stdcm_debug:s3_not_configured";
};
export type SpeedLimits = {
  default_speed_limit_tag?: string | null;
  speed_limit_tags: {
    [key: string]: number;
  };
};
export type StdcmSearchEnvironmentResponse = {
  /** Map of a gauge with their authorized track section ids.
    None means no zones restrictions. */
  allowed_tracks:
    | {
        [key: string]: string[];
      }
    | {
        [key: string]: string[];
      };
  electrical_profile_set_id?: number | null;
  enabled_from: string;
  enabled_until: string;
  /** List of operational points where stop is mandatory */
  forced_op_stops?: OperationalPointStop[] | null;
  id: number;
  infra_id: number;
  operational_points?: number[] | null;
  operational_points_id_filtered?: string[] | null;
  search_window_begin: string;
  search_window_end: string;
  speed_limits?: null | SpeedLimits;
  temporary_speed_limit_group_id?: number | null;
  timetable_id: number;
  work_schedule_group_id?: number | null;
};
export type StdcmSearchEnvironment = {
  /** Map of a key (ex. loading gauge) with their allowed track section ids. */
  allowed_tracks:
    | {
        [key: string]: string[];
      }
    | {
        [key: string]: string[];
      };
  default_speed_limit_tag?: string | null;
  electrical_profile_set_id?: number;
  /** The time window start point where the environment is enabled. */
  enabled_from: string;
  /** The time window end point where the environment is enabled.
    This value is usually lower than the `search_window_begin`, since a search is performed before the train rolls. */
  enabled_until: string;
  /** List of operational points where stop is mandatory */
  forced_op_stops: OperationalPointStop[] | null;
  id: number;
  infra_id: number;
  operational_points: number[];
  operational_points_id_filtered: string[];
  /** The start of the search time window.
    Usually, trains schedules from the `timetable_id` runs within this window. */
  search_window_begin: string;
  /** The end of the search time window. */
  search_window_end: string;
  /** Map of speed limit tag with their value */
  speed_limit_tags: {
    [key: string]: number;
  };
  temporary_speed_limit_group_id?: number;
  timetable_id: number;
  work_schedule_group_id?: number;
};
export type StdcmSearchEnvironmentCreateForm = {
  allowed_tracks?:
    | {
        [key: string]: string[];
      }
    | {
        [key: string]: string[];
      };
  electrical_profile_set_id?: number | null;
  enabled_from: string;
  enabled_until: string;
  forced_op_stops?: OperationalPointStop[] | null;
  infra_id: number;
  operational_points?: number[] | null;
  operational_points_id_filtered?: string[] | null;
  search_window_begin: string;
  search_window_end: string;
  speed_limits?: null | SpeedLimits;
  temporary_speed_limit_group_id?: number | null;
  timetable_id: number;
  work_schedule_group_id?: number | null;
};
export type EditoastStdcmSearchEnvNotFound = {
  context: {
    env_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:stdcm_search_env:not_found";
};
export type StdcmRequest = {
  created_by: number;
  id: number;
  rmi_id: string;
  trace_id?: string | null;
};
export type ListStdcmRequestResponse = {
  links: {
    next?: string | null;
  };
  requests: StdcmRequest[];
};
export type EditoastStdcmRequestNotUser = {
  context: object;
  message: string;
  status: 401;
  type: "editoast:stdcm_request:not_user";
};
export type EditoastStdcmRequestForbidden = {
  context: object;
  message: string;
  status: 403;
  type: "editoast:stdcm_request:forbidden";
};
export type EditoastStdcmRequestMalformedParameters = {
  context: object;
  message: string;
  status: 422;
  type: "editoast:stdcm_request:malformed_parameters";
};
export type EditoastStdcmRequestPostNotUser = {
  context: object;
  message: string;
  status: 401;
  type: "editoast:stdcm_request_post:not_user";
};
export type StdcmRequestForm = {
  rmi_id: string;
  trace_id?: string | null;
};
export type EditoastStdcmRequestDeleteNotFound = {
  context: {
    id: number;
  };
  message: string;
  status: 404;
  type: "editoast:stdcm_request_delete:not_found";
};
export type StudyWithScenarios = Study & {
  scenarios_count: number;
};
export type StudyCreateForm = {
  actual_end_date?: string | null;
  budget?: number | null;
  business_code?: string | null;
  description?: string | null;
  expected_end_date?: string | null;
  name: string;
  project_id: number;
  service_code?: string | null;
  start_date?: string | null;
  state: string;
  study_type?: string | null;
  tags?: Tags;
};
export type StudyResponse = Study & {
  project: Project;
  scenarios_count: number;
};
export type StudyPatchForm = {
  actual_end_date?: string | null;
  budget?: number | null;
  business_code?: string | null;
  description?: string | null;
  expected_end_date?: string | null;
  name?: string | null;
  service_code?: string | null;
  start_date?: string | null;
  state?: string | null;
  study_type?: string | null;
  tags?: null | Tags;
};
export type SubCategoryColor = string;
export type SubCategory = {
  background_color: SubCategoryColor;
  code: string;
  color: SubCategoryColor;
  hovered_color: SubCategoryColor;
  main_category: TrainMainCategory;
  name: string;
};
export type SubCategoryPage = PaginationStats & {
  results: SubCategory[];
};
export type EditoastSubCategoriesCodeAlreadyUsed = {
  context: {
    code: string;
  };
  message: string;
  status: 400;
  type: "editoast:sub_categories:code_already_used";
};
export type EditoastSubCategoriesNotFound = {
  context: {
    code: string;
  };
  message: string;
  status: 404;
  type: "editoast:sub_categories:not_found";
};
export type EditoastTemporarySpeedLimitNameAlreadyUsed = {
  context: {
    name: string;
  };
  message: string;
  status: 400;
  type: "editoast:temporary_speed_limit:name_already_used";
};
export type Timetable = {
  catalog_entry_id?: number | null;
  description: string;
  id: number;
  is_train_schedule_set: boolean;
  name?: string | null;
  published: boolean;
  train_schedule_set_id?: number | null;
  type: TimetableType;
};
export type StrictlyPositiveDuration = string;
export type TimetableRange = {
  start_time: number;
  time_window: StrictlyPositiveDuration;
};
export type InnerTimetable = {
  ranges?: TimetableRange[] | null;
  timetable: Timetable;
};
export type TimetableResponse = Timetable & {
  inners: InnerTimetable[];
  train_schedules_count: number;
};
export type ListTimetablesResponse = PaginationStats & {
  results: TimetableResponse[];
};
export type TimetableResult = {
  catalog_entry_id?: number | null;
  description: string;
  id: number;
  is_train_schedule_set: boolean;
  name?: string | null;
  published: boolean;
  type: TimetableType;
};
export type TimetableForm = {
  catalog_entry_id?: number | null;
  description?: string;
  is_train_schedule_set?: boolean;
  name?: string | null;
  published?: boolean;
  type: TimetableType;
};
export type TimetablePatchForm = {
  catalog_entry_id?: number | null;
  description?: string | null;
  name?: string | null;
  published?: boolean | null;
};
export type CoreConflictType = "Spacing" | "Routing";
export type CoreConflictRequirement = {
  /** Duration of the time range in ms (difference between the latest end time and the earliest start_time for any zone use in this conflict). */
  duration: number;
  /** Start of the time range during which the zone is contested: elapsed ms since the implicit
    'request base time'. Earliest start time for any zone use.
    
    The implicit 'request base time' is the same over the whole request
    (`trains_requirements` and `work_schedules`) and response.
    Example: `1970-01-01T00:00:00Z` for calendar timetables; the timetable start for hourly
    timetables. */
  start_time: number;
  zone: string;
};
export type Conflict = {
  /** Type of the conflict */
  conflict_type: CoreConflictType;
  /** Duration of the conflict in ms. */
  duration: number;
  /** List of requirements causing the conflict */
  requirements: CoreConflictRequirement[];
  /** Start of the conflict time range: elapsed ms since an implicit 'request base time'.
    This is the *union* of all the conflicting time ranges.
    
    The implicit 'request base time' is the same as the train schedules' `start_time`
    frame in this timetable.
    Example: `1970-01-01T00:00:00Z` for calendar timetables; the timetable start for hourly
    timetables. */
  start_time: number;
  /** List of trains involved in the conflict. */
  train_ids: (
    | {
        index: number;
        train_schedule_id: number;
        type: "base";
      }
    | {
        exception_id: number;
        index: number;
        train_schedule_id: number;
        type: "modified";
      }
    | {
        exception_id: number;
        train_schedule_id: number;
        type: "created";
      }
  )[];
  /** List of work schedule ids involved in the conflict */
  work_schedule_ids: number[];
};
export type CoreTrainRequirementsById = {
  routing_requirements: CoreRoutingRequirement[];
  spacing_requirements: CoreSpacingRequirement[];
  train_id: string;
  /** ID that can be used to find the train in tools other than OSRD. Used in debug traces. */
  train_name: string;
};
export type EditoastTimetableNotFound = {
  context: {
    timetable_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:timetable:not_found";
};
export type StdcmProgressionEvent = {
  best_travel_time: number;
  point: GeoJsonPoint;
};
export type StdcmLastReachedOperationalPoint = {
  arrival_time: string;
  geographic: GeoJsonPoint;
  operational_point: OperationalPoint;
};
export type StdcmConflictingWorkSchedule = {
  end_date_time: string;
  last_op: OperationalPoint;
  start_date_time: string;
};
export type InternalError = {
  context: {
    [key: string]: unknown;
  };
  message: string;
  status?: number;
  type: string;
};
export type SimulationResponse =
  | (SimulationResponseSuccess & {
      status: "success";
    })
  | {
      pathfinding_failed: PathfindingFailure;
      status: "pathfinding_failed";
    }
  | {
      core_error: InternalError;
      status: "simulation_failed";
    };
export type StdcmResponse =
  | {
      departure_time: string;
      pathfinding_result: CorePathfindingResult;
      simulation: SimulationResponseSuccess;
      status: "success";
    }
  | {
      last_reached_operational_point?: null | StdcmLastReachedOperationalPoint;
      most_blocking_work_schedules: StdcmConflictingWorkSchedule[];
      nearest_to_destination_work_schedules: StdcmConflictingWorkSchedule[];
      partial_pathfinding_result?: null | CorePathfindingResult;
      status: "path_not_found";
    }
  | {
      error: SimulationResponse;
      status: "preprocessing_simulation_error";
    }
  | {
      error: InternalError;
      status: "internal_error";
    };
export type ConsistConfiguration = {
  loading_gauge_type?: null | LoadingGaugeType;
  /** Velocity in m·s⁻¹ */
  max_speed?: number | null;
  rolling_stock_id: number;
  /** Train categories for speed limits */
  speed_limit_tag?: string | null;
  /** Length in m */
  total_length?: number | null;
  /** Mass in kg */
  total_mass?: number | null;
  towed_rolling_stock_id?: number | null;
};
export type ConsistSchedule = {
  /** Indexes of steps where consist change occur
    It should not contain 0 and len(steps) and should be increasing */
  boundaries: number[];
  /** Consist configuration for each segment
    It should contain one more element than boundaries */
  values: ConsistConfiguration[];
};
export type StepTimingData = {
  /** Time at which the train should arrive at the location */
  arrival_time: string;
  /** The train may arrive up to this duration after the expected arrival time */
  arrival_time_tolerance_after: number;
  /** The train may arrive up to this duration before the expected arrival time */
  arrival_time_tolerance_before: number;
};
export type StdcmPathfindingItem = {
  /** The stop duration in milliseconds, None if the train does not stop. */
  duration?: number | null;
  /** The associated location */
  pathfinding_item: PathfindingItem;
  timing_data?: null | StepTimingData;
};
export type Distribution = "STANDARD" | "MARECO";
export type ConstraintDistributionChangeGroup = {
  value: Distribution;
};
export type InitialSpeedChangeGroup = {
  value: number;
};
export type LabelsChangeGroup = {
  value: string[];
};
export type OptionsChangeGroup = {
  value: TrainScheduleOptions;
};
export type PathAndScheduleChangeGroup = {
  margins: Margins;
  path: PathItem[];
  power_restrictions: PowerRestrictionItem[];
  schedule: ScheduleItem[];
};
export type RollingStockChangeGroup = {
  comfort: Comfort;
  rolling_stock_name: string;
};
export type TrainCategory =
  | {
      main_category: TrainMainCategory;
    }
  | {
      sub_category_code: string;
    };
export type RollingStockCategoryChangeGroup = {
  value?: null | TrainCategory;
};
export type SpeedLimitTagChangeGroup = {
  value?: null | NonBlankString;
};
export type StartTimeChangeGroup = {
  /** For calendar timetables: elapsed ms since 1970-01-01T00:00:00Z.
    For hourly timetables: elapsed ms since the timetable start. */
  value: number;
};
export type TrainNameChangeGroup = {
  value: string;
};
export type TrainScheduleExceptionChangeGroups = {
  constraint_distribution?: ConstraintDistributionChangeGroup;
  initial_speed?: InitialSpeedChangeGroup;
  labels?: LabelsChangeGroup;
  options?: OptionsChangeGroup;
  path_and_schedule?: PathAndScheduleChangeGroup;
  rolling_stock?: RollingStockChangeGroup;
  rolling_stock_category?: RollingStockCategoryChangeGroup;
  speed_limit_tag?: SpeedLimitTagChangeGroup;
  start_time?: StartTimeChangeGroup;
  train_name?: TrainNameChangeGroup;
};
export type TrainScheduleException = {
  change_groups: TrainScheduleExceptionChangeGroups;
  disabled: boolean;
  id: number;
  key?: string | null;
  /** If None the exception is created, otherwise it is a modified exception */
  occurrence_index?: number;
  timetable_id: number;
  train_schedule_id: number;
};
export type EditoastTrainScheduleExceptionOccurrenceIndexAlreadyUsed = {
  context: {
    occurrence_index: string;
  };
  message: string;
  status: 400;
  type: "editoast:train_schedule_exception:occurrence_index_already_used";
};
export type EditoastTrainScheduleExceptionInvalidOccurrenceIndex = {
  context: {
    interval: string;
    occurrence_index: number;
    time_window: string;
    train_schedule_id: number;
  };
  message: string;
  status: 400;
  type: "editoast:train_schedule_exception:invalid_occurrence_index";
};
export type EditoastTrainScheduleExceptionNotPacedTrain = {
  context: {
    train_schedule_id: number;
  };
  message: string;
  status: 400;
  type: "editoast:train_schedule_exception:not_paced_train";
};
export type EditoastTrainScheduleExceptionTrainScheduleNotFound = {
  context: {
    train_schedule_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:train_schedule_exception:train_schedule_not_found";
};
export type LinkingOccurrenceId =
  | {
      train_schedule_id: number;
      train_schedule_instance_index?: number | null;
      type: "unique";
    }
  | {
      occurrence_index: number;
      train_schedule_id: number;
      train_schedule_instance_index?: number | null;
      type: "paced_occurrence";
    }
  | {
      added_exception_id: number;
      train_schedule_id: number;
      train_schedule_instance_index?: number | null;
      type: "added_exception";
    };
export type EditoastTrainScheduleLinkingTrainSchedulesNotFound = {
  context: {
    ids: number[];
  };
  message: string;
  status: 404;
  type: "editoast:train_schedule_linking:train_schedules_not_found";
};
export type EditoastTrainScheduleLinkingSourceAlreadyUsed = {
  context: {
    occurrence: string;
  };
  message: string;
  status: 409;
  type: "editoast:train_schedule_linking:source_already_used";
};
export type EditoastTrainScheduleLinkingTargetAlreadyUsed = {
  context: {
    occurrence: string;
  };
  message: string;
  status: 409;
  type: "editoast:train_schedule_linking:target_already_used";
};
export type EditoastTrainScheduleLinkingRequestIncompatibleWithTimetableType = {
  context: {
    timetable_id: number;
    timetable_type: "CALENDAR" | "HOURLY";
  };
  message: string;
  status: 409;
  type: "editoast:train_schedule_linking:request_incompatible_with_timetable_type";
};
export type EditoastTrainScheduleLinkingDifferentPacedTrainTimeWindows = {
  context: {
    source_train_schedule_id: number;
    target_train_schedule_id: number;
  };
  message: string;
  status: 409;
  type: "editoast:train_schedule_linking:different_paced_train_time_windows";
};
export type LinkingCreateForm = {
  source: LinkingOccurrenceId;
  target: LinkingOccurrenceId;
};
export type PacedTrainException = {
  occurrence_index?: number;
} & {
  constraint_distribution?: ConstraintDistributionChangeGroup;
  initial_speed?: InitialSpeedChangeGroup;
  labels?: LabelsChangeGroup;
  options?: OptionsChangeGroup;
  path_and_schedule?: PathAndScheduleChangeGroup;
  rolling_stock?: RollingStockChangeGroup;
  rolling_stock_category?: RollingStockCategoryChangeGroup;
  speed_limit_tag?: SpeedLimitTagChangeGroup;
  start_time?: StartTimeChangeGroup;
  train_name?: TrainNameChangeGroup;
} & {
  disabled?: boolean;
  /** TODO The new exception table id (for incremental migration) */
  id?: number | null;
  /** Unique key for the exception within the paced train, required and generated by the frontend. */
  key: string;
};
export type TrainSchedule = {
  category?: null | TrainCategory;
  comfort?: Comfort;
  constraint_distribution: Distribution;
  initial_speed?: number;
  labels?: string[];
  margins?: Margins;
  options?: TrainScheduleOptions;
  path: PathItem[];
  power_restrictions?: {
    from: string;
    to: string;
    value: string;
  }[];
  rolling_stock_name: string;
  schedule?: ScheduleItem[];
  speed_limit_tag?: null | NonBlankString;
  /** For calendar timetables: elapsed ms since 1970-01-01T00:00:00Z.
    For hourly timetables: elapsed ms since the timetable start. */
  start_time: number;
  train_name: string;
} & {
  paced?: null | {
    exceptions: PacedTrainException[];
    /** Time between two occurrences, an ISO 8601 format is expected */
    interval: StrictlyPositiveDuration;
    /** Duration of the paced train, an ISO 8601 format is expected */
    time_window: StrictlyPositiveDuration;
  };
};
export type TrainScheduleResponse = TrainSchedule & {
  id: number;
  timetable_id: number;
};
export type TowedRollingStock = {
  /** Acceleration in m·s⁻² */
  comfort_acceleration: number;
  /** Acceleration in m·s⁻² */
  const_gamma: number;
  id: number;
  inertia_coefficient: number;
  label: string;
  /** Length in m */
  length: number;
  locked: boolean;
  /** Mass in kg */
  mass: number;
  /** Velocity in m·s⁻¹ */
  max_speed?: number | null;
  name: string;
  railjson_version: string;
  rolling_resistance: RollingResistancePerWeight;
  /** Acceleration in m·s⁻² */
  startup_acceleration: number;
  version: number;
};
export type TowedRollingStockForm = {
  /** Acceleration in m·s⁻² */
  comfort_acceleration: number;
  /**  The constant gamma braking coefficient used when NOT circulating
     under ETCS/ERTMS signaling system
    Acceleration in m·s⁻² */
  const_gamma: number;
  inertia_coefficient: number;
  label: string;
  /** Length in m */
  length: number;
  /** Mass in kg */
  mass: number;
  /** Velocity in m·s⁻¹ */
  max_speed?: number | null;
  name: string;
  railjson_version?: string;
  rolling_resistance: RollingResistancePerWeight;
  /** Acceleration in m·s⁻² */
  startup_acceleration: number;
};
export type EditoastTowedRollingStocksIdNotFound = {
  context: {
    towed_rolling_stock_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:towed_rolling_stocks:id_not_found";
};
export type EditoastTowedRollingStocksIsLocked = {
  context: {
    towed_rolling_stock_id: number;
  };
  message: string;
  status: 409;
  type: "editoast:towed_rolling_stocks:is_locked";
};
export type TowedRollingStockLockedForm = {
  /** New locked value */
  locked: boolean;
};
export type EditoastTrainScheduleExceptionNotFound = {
  context: {
    exception_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:train_schedule_exception:not_found";
};
export type EditoastTrainScheduleExceptionBatchNotFound = {
  context: object;
  message: string;
  status: 404;
  type: "editoast:train_schedule_exception:batch_not_found";
};
export type TrainScheduleSet = {
  catalog_entry_id?: number | null;
  description: string;
  id: number;
  name?: string | null;
  published: boolean;
  timetable_id: number;
  type: TimetableType;
};
export type TrainScheduleSetResponse = TrainScheduleSet & {
  train_schedule_count: number;
};
export type TrainScheduleSetForm = {
  catalog_entry_id?: number | null;
  description: string;
  name?: string | null;
  published: boolean;
  type: TimetableType;
};
export type EditoastTrainScheduleSetNotFound = {
  context: {
    train_schedule_set_id: number;
  };
  message: string;
  status: 404;
  type: "editoast:train_schedule_set:not_found";
};
export type TrainScheduleSetUpdateForm = {
  catalog_entry_id?: number | null;
  description: string;
  name?: string | null;
  published: boolean;
};
export type EditoastTrainScheduleLinkingNotFoundInBatch = {
  context: {
    count: number;
  };
  message: string;
  status: 404;
  type: "editoast:train_schedule_linking:not_found_in_batch";
};
export type CoreSignalUpdate = {
  /** The labels of the new aspect */
  aspect_label: string;
  /** Whether the signal is blinking */
  blinking: boolean;
  /** The color of the aspect
    (Bits 24-31 are alpha, 16-23 are red, 8-15 are green, 0-7 are blue) */
  color: number;
  /** The route ends at this position in mm on the train path */
  position_end: number;
  /** The route starts at this position in mm on the train path */
  position_start: number;
  /** The id of the updated signal */
  signal_id: string;
  /** The name of the signaling system of the signal */
  signaling_system: string;
  /** The aspects stop being displayed at this time (number of ms since `departure_time`) */
  time_end: number;
  /** The aspects start being displayed at this time (number of ms since `departure_time`) */
  time_start: number;
};
export type OccupancyBlocksTrainScheduleResult = {
  /** Exceptions whose blocks are different from the paced train */
  exceptions: {
    [key: string]: CoreSignalUpdate[];
  };
  /** Train schedule */
  train_schedule: CoreSignalUpdate[];
};
export type OccupancyBlockForm = {
  electrical_profile_set_id?: number | null;
  ids: number[];
  infra_id: number;
  path: CoreTrainPath;
};
export type SpaceTimeCurve = {
  /** List of positions of a train in mm
    Both positions and times must have the same length */
  positions: number[];
  /** List of times in ms since `departure_time` associated to a position */
  times: number[];
};
export type ProjectPathTrainScheduleResult = {
  /** Exceptions whose projection is different from the train schedule when it has a paced */
  exceptions: {
    [key: string]: SpaceTimeCurve[];
  };
  /** Train schedule */
  train_schedule: SpaceTimeCurve[];
};
export type ProjectPathForm = {
  electrical_profile_set_id?: number | null;
  ids: number[];
  infra_id: number;
  track_section_ranges: {
    /** The beginning of the range in mm. */
    begin: number;
    /** The direction of the range. */
    direction: Direction;
    /** The end of the range in mm. */
    end: number;
    /** The track section identifier. */
    track_section: string;
  }[];
};
export type SimulationSummaryResult =
  | {
      /** Total energy consumption of a train in kWh */
      energy_consumption: number;
      /** Length of a path in mm */
      length: number;
      /** Whether the final path times respect the input margins for each train schedule path item.
    The length of this array is the number of path items in the train schedule used as input for the simulation.
    Important: `true` means the provisional time is acceptable margin-wise, not *precisely* respecting the margin. */
      path_item_respect_margins: boolean[];
      /** Whether each path item in the train schedule is reached on time.
    The length of this array is the number of path items in the train schedule used as input for the simulation.
    Important: `true` doesn't mean the path item has been reached *precisely* at the requested time. Instead, it means it reached the path item at an acceptable time. */
      path_item_respect_times: boolean[];
      /** Base simulation time for each train schedule path item.
    The length of this array is the number of path items in the train schedule used as input for the simulation.
    The first value is always `0` (beginning of the path) and the last one, the total time of the simulation (end of the path) */
      path_item_times_base: number[];
      /** Final simulation time for each train schedule path item.
    The length of this array is the number of path items in the train schedule used as input for the simulation.
    The first value is always `0` (beginning of the path) and the last one, the total time of the simulation (end of the path) */
      path_item_times_final: number[];
      /** Provisional simulation time for each train schedule path item.
    The length of this array is the number of path items in the train schedule used as input for the simulation.
    The first value is always `0` (beginning of the path) and the last one, the total time of the simulation (end of the path) */
      path_item_times_provisional: number[];
      status: "success";
      /** Travel time in ms */
      time: number;
    }
  | (CorePathfindingNotFound & {
      status: "pathfinding_not_found";
    })
  | {
      error_type: string;
      status: "simulation_failed";
    }
  | (CorePathfindingInputError & {
      status: "pathfinding_input_error";
    });
export type TrainScheduleSimulationSummaryResult = {
  /** The key is the `exception_id` */
  exceptions: {
    [key: string]: SimulationSummaryResult;
  };
  train_schedule: SimulationSummaryResult;
};
export type PathItemRelativeLocation =
  | {
      /** Path item key, when the operational point matches an item in the input path */
      path_item_key: NonBlankString;
      type: "exact_path_item";
    }
  | {
      /** Following path item key, when the operational point is not one of the input path items */
      following_path_item_key: NonBlankString;
      /** Previous path item key, when the operational point is not one of the input path items */
      previous_path_item_key: NonBlankString;
      type: "between_path_items";
    };
export type CoreSimpleEnvelope = {
  /** List of positions of a train
    Both positions (in mm) and times (in ms) must have the same length */
  positions: number[];
  /** List of speeds (in m/s) associated to a position */
  speeds: number[];
  /** List of times (in ms) associated to a position */
  times: number[];
};
export type CoreEtcsConflictCurves = {
  conflict_type: CoreConflictType;
  guidance: CoreSimpleEnvelope;
  indication: CoreSimpleEnvelope;
  permitted_speed: CoreSimpleEnvelope;
};
export type CoreEtcsCurves = {
  guidance: CoreSimpleEnvelope;
  indication?: null | CoreSimpleEnvelope;
  permitted_speed: CoreSimpleEnvelope;
};
export type CoreEtcsBrakingCurvesResponse = {
  /** List of ETCS conflict braking curves associated to the train schedule's ETCS signals.
    For each non-route delimiter (F) signal, the associated spacing conflict curve is returned.
    For each route delimiter (Nf) signal, 2 sets of curves are returned, associated to the
    corresponding potential spacing or routing conflict. */
  conflicts: CoreEtcsConflictCurves[];
  /** List of ETCS braking curves associated to the train schedule's ETCS slowdowns */
  slowdowns: CoreEtcsCurves[];
  /** List of ETCS braking curves associated to the train schedule's ETCS stops */
  stops: CoreEtcsCurves[];
};
export type Version = {
  git_describe: string | null;
};
export type WorkScheduleItemForm = {
  end_date_time: string;
  obj_id: string;
  start_date_time: string;
  track_ranges: TrackRange[];
  work_schedule_type: "CATENARY" | "TRACK";
};
export type WorkScheduleType = "CATENARY" | "TRACK";
export type WorkSchedule = {
  end_date_time: string;
  id: number;
  obj_id: string;
  start_date_time: string;
  track_ranges: TrackRange[];
  work_schedule_group_id: number;
  work_schedule_type: WorkScheduleType;
};
export type Intersection = {
  /** Distance of the end of the intersection relative to the beginning of the path */
  end: number;
  /** Distance of the beginning of the intersection relative to the beginning of the path */
  start: number;
};
export type WorkerStatus = "NOT_READY" | "LOADING" | "READY" | "ERROR";
