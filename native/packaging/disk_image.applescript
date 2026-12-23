on run {volumeName}
	with timeout of 60 seconds
		tell application "Finder"
			tell disk volumeName
				open
				tell container window
					set current view to icon view
					set toolbar visible to false
					set statusbar visible to false
					set the bounds to {10, 60, 670, 460}
				end tell
				set look to the icon view options of container window
				tell look
					set icon size to 128
					set text size to 16
					set arrangement to not arranged
				end tell
				set background picture of look to file ".background:dmg-background.png"
				set position of item "Glyph.app" to {180, 170}
				set the extension hidden of item "Glyph.app" to true
				set position of item "Applications" to {480, 170}
				close
				open
				delay 1
				tell container window
					set statusbar visible to false
					set the bounds to {10, 60, 660, 450}
				end tell
				delay 1
				tell container window to set the bounds to {10, 60, 670, 460}
				delay 3
				close
			end tell
		end tell
	end timeout
	repeat 20 times
		try
			do shell script "test -s " & quoted form of ("/Volumes/" & volumeName & "/.DS_Store")
			return
		end try
		delay 1
	end repeat
	error "Finder kept no arrangement"
end run
