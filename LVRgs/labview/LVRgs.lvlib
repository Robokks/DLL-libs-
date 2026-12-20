<?xml version='1.0' encoding='UTF-8'?>
<Library LVVersion="26008000">
	<Property Name="NI.Lib.Description" Type="Str">LVRgs: LabVIEW wrapper VIs for the robotic gear shifter DLL (lvrgs.dll). One Call Library Function node per exported function (C calling convention, run in any thread, library name lvrgs.*). DLL errors become LabVIEW errors 5000 + DLL code; RGS faults and interlocks are outputs, not errors. Put lvrgs.dll (LVRgs_x64.dll or LVRgs_x86.dll renamed, matching the LabVIEW bitness) next to the VIs or the top-level VI. Header: LVRgs/lvrgs.h. Spec: docs/LabVIEW_VI_Build_Guide.md.</Property>
	<Property Name="NI.Lib.Icon" Type="Bin">*A#!!!!!!!)!"1!&amp;!!!-!%!!!@````]!!!!"!!%!!!(]!!!*Q(C=\&gt;7R=2MR%!81N=?"5Q&lt;/07RB7W!,&lt;'&amp;&lt;9+K1,7Q,&lt;)%N&lt;!NMA3X)DW?-RJ(JQ"I\%%Z,(@`BA#==ZB3RN;]28_,V7@PWW`:R`&gt;HV*SU_WE@\N_XF[3:^^TX\+2YP)D7K6;G-RV3P)R`ZS%=_]J'XP/5N&lt;XH,7V\SEJ?]Z#5P?=J4HP+5JTTFWS%0?=B$DD1G(R/.1==!IT.+D)`B':\B'2Z@9XC':XC':XBUC?%:HO%:HO&amp;R7QT0]!T0]!S0I4&lt;*&lt;)?=:XA-(]X40-X40-VDSGC?"GC4N9(&lt;)"D2,L;4ZGG?ZH%;T&gt;-]T&gt;-]T?.S.%`T.%`T.)^&lt;NF8J4@-YZ$S'C?)JHO)JHO)R&gt;"20]220]230[;*YCK=ASI2F=)1I.Z5/Z5PR&amp;)^@54T&amp;5TT&amp;5TQO&lt;5_INJ6Z;"[(H#&gt;ZEC&gt;ZEC&gt;Z$"(*ETT*ETT*9^B)HO2*HO2*(F.&amp;]C20]C2)GN4UE1:,.[:/+5A?0^NOS?UJ^3&lt;*\9B9GT@7JISVW7*NIFC&lt;)^:$D`5Q9TWE7)M@;V&amp;D,6;M29DVR]6#R],%GC47T9_/=@&gt;Z5V&gt;V57&gt;V5E&gt;V5(OV?^T[FTP?\`?YX7ZRP6\D=LH%_8S/U_E5R_-R$I&gt;$\0@\W/VW&lt;[_"\Y[X&amp;],0^^+,]T_J&gt;`J@_B_]'_.T`$KO.@I"XC-_N!!!!!!</Property>
	<Property Name="NI.Lib.SourceVersion" Type="Int">637566976</Property>
	<Property Name="NI.Lib.Version" Type="Str">1.0.0.0</Property>
	<Property Name="NI.LV.All.SourceOnly" Type="Bool">true</Property>
	<Item Name="Controls" Type="Folder">
		<Item Name="RGS Config.ctl" Type="VI" URL="../Controls/Config/RGS Config.ctl"/>
		<Item Name="RGS Gear Row.ctl" Type="VI" URL="../Controls/Config/RGS Gear Row.ctl"/>
		<Item Name="RGS Home Mode.ctl" Type="VI" URL="../Controls/Config/RGS Home Mode.ctl"/>
		<Item Name="RGS Inputs.ctl" Type="VI" URL="../Controls/IO/RGS Inputs.ctl"/>
		<Item Name="RGS Manual To Auto.ctl" Type="VI" URL="../Controls/Config/RGS Manual To Auto.ctl"/>
		<Item Name="RGS Mode.ctl" Type="VI" URL="../Controls/IO/RGS Mode.ctl"/>
		<Item Name="RGS Outputs.ctl" Type="VI" URL="../Controls/IO/RGS Outputs.ctl"/>
		<Item Name="RGS Phase.ctl" Type="VI" URL="../Controls/IO/RGS Phase.ctl"/>
		<Item Name="RGS Range.ctl" Type="VI" URL="../Controls/Config/RGS Range.ctl"/>
		<Item Name="RGS Shift Axis.ctl" Type="VI" URL="../Controls/Config/RGS Shift Axis.ctl"/>
		<Item Name="RGS State.ctl" Type="VI" URL="../Controls/IO/RGS State.ctl"/>
		<Item Name="RGS Target Gear.ctl" Type="VI" URL="../Controls/IO/RGS Target Gear.ctl"/>
		<Item Name="RGS Target Range.ctl" Type="VI" URL="../Controls/IO/RGS Target Range.ctl"/>
		<Item Name="RGS Torque Unit.ctl" Type="VI" URL="../Controls/Config/RGS Torque Unit.ctl"/>
	</Item>
	<Item Name="Examples" Type="Folder">
		<Item Name="RGS Example Add Default Neutral.vi" Type="VI" URL="../Examples/RGS Example Add Default Neutral.vi"/>
		<Item Name="RGS Example Axes Table.vi" Type="VI" URL="../Examples/RGS Example Axes Table.vi"/>
		<Item Name="RGS Example Build Inputs.vi" Type="VI" URL="../Examples/RGS Example Build Inputs.vi"/>
		<Item Name="RGS Example Command.vi" Type="VI" URL="../Examples/RGS Example Command.vi"/>
		<Item Name="RGS Example Display.vi" Type="VI" URL="../Examples/RGS Example Display.vi"/>
		<Item Name="RGS Example Loop Timing.vi" Type="VI" URL="../Examples/RGS Example Loop Timing.vi"/>
		<Item Name="RGS Example Panel HMI.vi" Type="VI" URL="../Examples/RGS Example Panel HMI.vi"/>
		<Item Name="RGS Example Path Table.vi" Type="VI" URL="../Examples/RGS Example Path Table.vi"/>
		<Item Name="RGS Example Range Buttons.vi" Type="VI" URL="../Examples/RGS Example Range Buttons.vi"/>
		<Item Name="RGS Example Robot Model.vi" Type="VI" URL="../Examples/RGS Example Robot Model.vi"/>
		<Item Name="RGS Example Status Texts.vi" Type="VI" URL="../Examples/RGS Example Status Texts.vi"/>
		<Item Name="RGS Example Trail.vi" Type="VI" URL="../Examples/RGS Example Trail.vi"/>
		<Item Name="RGS Example XYZ Plot.vi" Type="VI" URL="../Examples/RGS Example XYZ Plot.vi"/>
		<Item Name="RGS Host Example 2.vi" Type="VI" URL="../Examples/RGS Host Example 2.vi"/>
		<Item Name="RGS Host Example.vi" Type="VI" URL="../Examples/RGS Host Example.vi"/>
	</Item>
	<Item Name="Private" Type="Folder">
		<Item Name="RGS Error Converter.vi" Type="VI" URL="../Private/RGS Error Converter.vi">
			<Property Name="NI.LibItem.Scope" Type="Int">2</Property>
		</Item>
		<Item Name="RGS Pack Config.vi" Type="VI" URL="../Private/Config/RGS Pack Config.vi">
			<Property Name="NI.LibItem.Scope" Type="Int">2</Property>
		</Item>
		<Item Name="RGS Pack Gear Row.vi" Type="VI" URL="../Private/Config/RGS Pack Gear Row.vi">
			<Property Name="NI.LibItem.Scope" Type="Int">2</Property>
		</Item>
		<Item Name="RGS Pack Inputs.vi" Type="VI" URL="../Private/IO/RGS Pack Inputs.vi">
			<Property Name="NI.LibItem.Scope" Type="Int">2</Property>
		</Item>
		<Item Name="RGS Unpack Outputs.vi" Type="VI" URL="../Private/IO/RGS Unpack Outputs.vi">
			<Property Name="NI.LibItem.Scope" Type="Int">2</Property>
		</Item>
	</Item>
	<Item Name="Public" Type="Folder">
		<Item Name="RGS Close.vi" Type="VI" URL="../Public/RGS Close.vi"/>
		<Item Name="RGS Configure.vi" Type="VI" URL="../Public/RGS Configure.vi"/>
		<Item Name="RGS Default Config.vi" Type="VI" URL="../Public/RGS Default Config.vi"/>
		<Item Name="RGS Execute Arrays.vi" Type="VI" URL="../Public/RGS Execute Arrays.vi"/>
		<Item Name="RGS Execute.vi" Type="VI" URL="../Public/RGS Execute.vi"/>
		<Item Name="RGS Get Error Text.vi" Type="VI" URL="../Public/Get Text/RGS Get Error Text.vi"/>
		<Item Name="RGS Get Event Text.vi" Type="VI" URL="../Public/Get Text/RGS Get Event Text.vi"/>
		<Item Name="RGS Get Fault Text.vi" Type="VI" URL="../Public/Get Text/RGS Get Fault Text.vi"/>
		<Item Name="RGS Get Interlock Text.vi" Type="VI" URL="../Public/Get Text/RGS Get Interlock Text.vi"/>
		<Item Name="RGS Get Location Text.vi" Type="VI" URL="../Public/Get Text/RGS Get Location Text.vi"/>
		<Item Name="RGS Get Path.vi" Type="VI" URL="../Public/RGS Get Path.vi"/>
		<Item Name="RGS Get Text.vi" Type="VI" URL="../Public/RGS Get Text.vi"/>
		<Item Name="RGS Get Trace.vi" Type="VI" URL="../Public/RGS Get Trace.vi"/>
		<Item Name="RGS Get Version.vi" Type="VI" URL="../Public/RGS Get Version.vi"/>
		<Item Name="RGS Init.vi" Type="VI" URL="../Public/RGS Init.vi"/>
	</Item>
	<Item Name="Tests" Type="Folder">
		<Item Name="RGS Default Neutral Test.vi" Type="VI" URL="../Tests/RGS Default Neutral Test.vi"/>
		<Item Name="RGS Execute Replay.vi" Type="VI" URL="../Tests/RGS Execute Replay.vi"/>
		<Item Name="RGS Execute Test.vi" Type="VI" URL="../Tests/RGS Execute Test.vi"/>
		<Item Name="RGS Init Configure Close Test.vi" Type="VI" URL="../Tests/RGS Init Configure Close Test.vi"/>
		<Item Name="RGS Pack Config Test.vi" Type="VI" URL="../Tests/RGS Pack Config Test.vi"/>
		<Item Name="RGS Pack IO Test.vi" Type="VI" URL="../Tests/RGS Pack IO Test.vi"/>
		<Item Name="RGS Test Check Error.vi" Type="VI" URL="../Tests/RGS Test Check Error.vi"/>
		<Item Name="RGS Test Machine Config.vi" Type="VI" URL="../Tests/RGS Test Machine Config.vi"/>
		<Item Name="RGS Test Max Difference.vi" Type="VI" URL="../Tests/RGS Test Max Difference.vi"/>
		<Item Name="RGS Trace Path Replay.vi" Type="VI" URL="../Tests/RGS Trace Path Replay.vi"/>
		<Item Name="RGS Trace Path Test.vi" Type="VI" URL="../Tests/RGS Trace Path Test.vi"/>
		<Item Name="RGS Unit Case 01 Layouts And Version.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 01 Layouts And Version.vi"/>
		<Item Name="RGS Unit Case 02 Not Homed Rejects Auto.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 02 Not Homed Rejects Auto.vi"/>
		<Item Name="RGS Unit Case 03 Homing Location Z Up.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 03 Homing Location Z Up.vi"/>
		<Item Name="RGS Unit Case 04 Homing Sequence.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 04 Homing Sequence.vi"/>
		<Item Name="RGS Unit Case 05 Shifts Different Lengths.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 05 Shifts Different Lengths.vi"/>
		<Item Name="RGS Unit Case 06 Range Change Both Neutrals.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 06 Range Change Both Neutrals.vi"/>
		<Item Name="RGS Unit Case 07 Range Mismatch Invalid Gear.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 07 Range Mismatch Invalid Gear.vi"/>
		<Item Name="RGS Unit Case 08 Blocked Engage Faults.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 08 Blocked Engage Faults.vi"/>
		<Item Name="RGS Unit Case 09 Short Block Recovers.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 09 Short Block Recovers.vi"/>
		<Item Name="RGS Unit Case 10 Stop Aborts.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 10 Stop Aborts.vi"/>
		<Item Name="RGS Unit Case 11 Manual Move Limits.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 11 Manual Move Limits.vi"/>
		<Item Name="RGS Unit Case 12 Texts And Trace.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 12 Texts And Trace.vi"/>
		<Item Name="RGS Unit Case 13 Errors.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Case 13 Errors.vi"/>
		<Item Name="RGS Unit Check Values.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Check Values.vi"/>
		<Item Name="RGS Unit H-Pattern Config.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit H-Pattern Config.vi"/>
		<Item Name="RGS Unit Replay.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Replay.vi"/>
		<Item Name="RGS Unit Report Line.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Report Line.vi"/>
		<Item Name="RGS Unit Robot Step.vi" Type="VI" URL="../Tests/Unit Cases/RGS Unit Robot Step.vi"/>
		<Item Name="RGS Unit Test.vi" Type="VI" URL="../Tests/RGS Unit Test.vi"/>
	</Item>
</Library>
